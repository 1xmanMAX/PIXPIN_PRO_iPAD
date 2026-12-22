//! El cuaderno del movil: un chat contigo mismo.
//!
//! Fotos, ficheros, notas de voz que se pasan a texto, dibujos y paginas de
//! plano, todo en una conversacion. Es la pata que en Windows no existe.
//!
//! Se guarda en `guardados.jsonl`, **una linea de JSON por mensaje**, y se
//! escribe anadiendo al final. Esa forma no es casual y conviene entenderla
//! antes de tocarla:
//!
//! - Guardar un mensaje es escribir una linea. No hay que releer ni
//!   reescribir el fichero entero, asi que guardar cuesta lo mismo con diez
//!   mensajes que con diez mil.
//! - **Una linea rota no invalida el resto.** Si se corta la luz a mitad de
//!   escribir, se pierde ese mensaje y no el cuaderno. Con un JSON unico —un
//!   array de mensajes— un corte a mitad deja un fichero que no abre, y se
//!   pierde todo.
//!
//! Este lector respeta esa promesa: una linea que no se entienda se salta y
//! se cuenta, nunca tumba la lectura.

use serde::{Deserialize, Serialize};

/// De que es cada mensaje.
///
/// Se guardan en mayusculas porque es como las escribe el Kotlin del movil.
/// Lo que no se reconozca cae en `Otra`, con su palabra dentro: una clase
/// nueva del movil tiene que poder leerse aqui, aunque sea para decir que no
/// se sabe ensenarla.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clase {
    #[serde(rename = "NOTA")]
    Nota,
    #[serde(rename = "IMAGEN")]
    Imagen,
    #[serde(rename = "ARCHIVO")]
    Archivo,
    #[serde(rename = "VOZ")]
    Voz,
    #[serde(rename = "DIBUJO")]
    Dibujo,
    #[serde(rename = "PAGINA")]
    Pagina,
    /// Un proyecto entero, como acceso directo. No copia nada.
    #[serde(rename = "PROYECTO")]
    Proyecto,
    /// Una mini-aplicacion: una lista de tareas, unos gastos. El documento
    /// entero va en `texto`.
    #[serde(rename = "MINIAPP")]
    MiniApp,
    #[serde(untagged)]
    Otra(String),
}

/// Las secciones del cuaderno, las mismas que `Seccion` en PinDesk Android.
///
/// Viven aqui y no en la interfaz porque son del dominio: que una nota de
/// voz sea «voz» no depende de como se pinte. La interfaz solo decide en
/// que orden se ensenan y con que aspecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seccion {
    /// La galeria del proyecto: **sus hojas**, en cuadricula y con su vista
    /// previa. Es la pantalla de proyectos de Android (`ui/Proyectos.kt`),
    /// que recorre `proyecto.hojas` y no la carpeta del disco.
    ///
    /// Un PDF importado deja UNA HOJA POR PAGINA (`motor/Proyectos.kt`,
    /// `dePdf`), asi que aqui salen todas sus paginas aunque no se haya
    /// dibujado en ellas. Lo que no es hoja —un `.html` suelto, una nota de
    /// voz, un archivo del chat— NO sale: el usuario lo pidio asi, «en la
    /// galeria solo aparezca lo mismo que aparece en la seccion de proyectos
    /// de Android».
    ///
    /// Es la primera porque es la que se abre al pulsar el titulo: lo que se
    /// quiere al entrar es VER lo que hay, no leer una lista.
    Galeria,
    Todo,
    Fotos,
    /// Los videos, aparte de las fotos (25-oct-2026, la ficha del chat al
    /// estilo de Telegram: «chat, fotos, videos, archivos, enlaces»). Son
    /// los ficheros con extension de video, lleguen como foto o como archivo.
    Videos,
    Archivos,
    /// Lo que lleva una direccion web en su texto (`http://`, `https://` o
    /// `www.`), como «Enlaces» de Telegram.
    Enlaces,
    Voz,
    Dibujos,
    Fijados,
    Buzon,
}

/// Las extensiones de video: las mismas que la familia «video» de los
/// colores por extension (`pindesk_ui::color_de_extension`).
const EXTENSIONES_DE_VIDEO: [&str; 9] = [
    "mp4", "mov", "avi", "mkv", "webm", "3gp", "m4v", "wmv", "flv",
];

/// Si un mensaje es un video: una foto o un archivo con extension de video.
pub fn es_video(m: &Mensaje) -> bool {
    matches!(m.clase, Some(Clase::Imagen | Clase::Archivo))
        && std::path::Path::new(&m.nombre)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                EXTENSIONES_DE_VIDEO
                    .iter()
                    .any(|v| v.eq_ignore_ascii_case(e))
            })
}

/// Si el texto lleva una direccion web: una palabra que empieza por
/// `http://`, `https://` o `www.` y tiene un punto en el servidor. Lo justo
/// para la seccion «Enlaces»; sacar cada enlace con su sitio es cosa de quien
/// los pinta.
pub fn tiene_enlace(texto: &str) -> bool {
    // **Primero lo barato** (Android 2fe381f8, matematica de los
    // algoritmos): toda direccion que sirve lleva `//` (`http://`,
    // `https://`) o `www.`, y pasar a minusculas no crea ni barras ni puntos
    // ni uves. Sin ninguno de los dos no hay enlace y no hace falta partir
    // el texto en palabras: es lo que pasa con casi todos los mensajes.
    if !texto.contains("//") && !contiene_www(texto) {
        return false;
    }
    texto.split_whitespace().any(|palabra| {
        let p = palabra
            .trim_start_matches(['(', '[', '<', '«', '"', '\''])
            .to_ascii_lowercase();
        let sin = ["https://", "http://", "www."]
            .iter()
            .find_map(|i| p.strip_prefix(i));
        sin.is_some_and(|resto| {
            let servidor = resto.split(['/', '?', '#']).next().unwrap_or("");
            let servidor = servidor.trim_end_matches(['.', ',', ';', ':', ')', ']', '>', '»', '"']);
            servidor.contains('.') && !servidor.starts_with('.')
        })
    })
}

/// El primer enlace de `texto`, con protocolo (`https://` delante si empieza
/// por `www.`) y sin la puntuacion pegada: el del Inbox de la Mesa. Uno con
/// protocolo gana a uno que empiece por `www.`, como en la tarjeta del chat.
pub fn primer_enlace(texto: &str) -> Option<String> {
    if !tiene_enlace(texto) {
        return None;
    }
    let palabras = || {
        texto.split_whitespace().map(|p| {
            p.trim_start_matches(['(', '[', '<', '«', '"', '\''])
                .trim_end_matches([
                    '.', ',', ';', ':', '!', '?', ')', ']', '}', '>', '»', '"', '\'',
                ])
        })
    };
    let con_protocolo = |p: &&str| {
        let p = p.to_ascii_lowercase();
        (p.starts_with("https://") || p.starts_with("http://")) && tiene_enlace(&p)
    };
    if let Some(p) = palabras().find(con_protocolo) {
        return Some(p.to_string());
    }
    palabras()
        .find(|p| tiene_enlace(p))
        .map(|p| format!("https://{p}"))
}

/// Si `texto` lleva `www.` con cualquier mezcla de mayusculas.
fn contiene_www(texto: &str) -> bool {
    texto
        .as_bytes()
        .windows(4)
        .any(|w| w[..3].eq_ignore_ascii_case(b"www") && w[3] == b'.')
}

impl Seccion {
    pub const TODAS: [Seccion; 10] = [
        Seccion::Galeria,
        Seccion::Todo,
        Seccion::Fotos,
        Seccion::Videos,
        Seccion::Archivos,
        Seccion::Enlaces,
        Seccion::Voz,
        Seccion::Dibujos,
        Seccion::Fijados,
        Seccion::Buzon,
    ];

    /// La clave de su nombre traducido.
    pub fn clave(self) -> &'static str {
        match self {
            Seccion::Galeria => "info-galeria",
            Seccion::Todo => "info-todo",
            Seccion::Fotos => "info-fotos",
            Seccion::Videos => "info-videos",
            Seccion::Archivos => "info-archivos",
            Seccion::Enlaces => "info-enlaces",
            Seccion::Voz => "info-voz",
            Seccion::Dibujos => "info-dibujos",
            Seccion::Fijados => "info-fijados",
            Seccion::Buzon => "info-buzon",
        }
    }

    /// Si se ensena como cuadricula. Lo que se mira va en cuadricula; lo que
    /// se lee, en filas.
    pub fn es_cuadricula(self) -> bool {
        matches!(
            self,
            Seccion::Galeria | Seccion::Fotos | Seccion::Videos | Seccion::Dibujos
        )
    }
}

/// Si un mensaje es un PDF anadido al proyecto.
///
/// Por la extension del nombre y no por la clase: un PDF llega como
/// `Clase::Archivo`, igual que un .docx o un .zip, y lo unico que lo
/// distingue es como se llama.
pub fn es_pdf(m: &Mensaje) -> bool {
    m.clase == Some(Clase::Archivo)
        && std::path::Path::new(&m.nombre)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Un mensaje del cuaderno.
///
/// Todo opcional salvo lo que identifica: el movil anade campos con el
/// tiempo, y un cuaderno escrito por una version mas nueva tiene que abrir
/// igual. Es la misma regla que los ajustes, el indice y el proyecto.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mensaje {
    pub id: String,
    /// Milisegundos desde 1970.
    pub cuando: i64,
    pub clase: Option<Clase>,
    pub texto: String,
    /// Ruta en el APARATO de origen. En Windows no significa nada por si
    /// sola; sirve para saber que fichero acompanaba al mensaje.
    pub ruta: Option<String>,
    pub nombre: String,
    pub bytes: i64,
    pub referencia: Option<String>,
    /// Pagina dentro de un PDF, cuando la clase es `Pagina`.
    pub pagina: Option<u32>,
    /// Duracion del audio en milisegundos, en una nota de voz.
    #[serde(rename = "duracionMs")]
    pub duracion_ms: i64,
    /// De que conversacion es. `None` es la general — y `None` y no cadena
    /// vacia porque es lo que ya tenian escrito los mensajes de antes de que
    /// existieran los proyectos.
    pub proyecto: Option<String>,
    /// La etiqueta que se le puso: un emoji, o nada.
    pub emoji: Option<String>,
    pub fijado: bool,
    #[serde(rename = "enBuzon")]
    pub en_buzon: bool,
    /// El texto de una nota de voz, si ya se paso a texto.
    pub transcripcion: Option<String>,
    /// De que tipo es una mini-aplicacion. Se guarda la palabra y no un
    /// numero: un numero cambia de significado en cuanto alguien reordena la
    /// lista, y lo guardado no se puede reordenar.
    pub miniapp: Option<String>,
    #[serde(rename = "respondeA")]
    pub responde_a: Option<String>,
    /// Los tres codigos (Android v0.50): el numero en su conversacion, la
    /// letra del aparato de antes, el codigo unico, el aparato donde nacio y
    /// de donde se copio.
    pub numero: i64,
    pub letra: Option<String>,
    pub uid: Option<String>,
    pub aparato: Option<String>,
    pub origen: Option<String>,
    /// **Es una version de otro mensaje** (Android v0.145.0, 27-oct-2026,
    /// «versiones vinculadas en los chats compartidos»): el codigo unico
    /// (`codigo_unico`) del original, el mismo en todos los aparatos. En un
    /// chat compartido, tocar lo de otra persona no lo cambia: hace una copia
    /// mia que lleva esto y contesta al original (`responde_a`). Ver
    /// `versiones` y `docs/manual-chats-compartidos.md`. No se escribe si no
    /// hay: un mensaje de siempre sale igual que antes.
    #[serde(rename = "versionDe", skip_serializing_if = "Option::is_none")]
    pub version_de: Option<String>,
    /// Que version es de su original (1, 2…), para nombrarla: «Version 2».
    /// Solo una etiqueta: dos aparatos pueden dar el mismo numero.
    #[serde(rename = "versionN", skip_serializing_if = "Option::is_none")]
    pub version_n: Option<i64>,
    /// Lo que no se entiende, tal cual: guardar no puede perder lo que
    /// anada una version de Android.
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}

impl Mensaje {
    pub fn codigo_unico(&self) -> String {
        crate::codigos::unico(self.uid.as_deref(), "m:", &self.id)
    }

    /// `47·K7Q2`, `47a` o nada.
    pub fn codigo_chat(&self) -> Option<String> {
        crate::codigos::de_chat(self.numero, self.aparato.as_deref(), self.letra.as_deref())
    }

    /// Si dos mensajes son la misma cosa: los tres codigos iguales.
    pub fn mismo_que(&self, otro: &Mensaje) -> bool {
        self.codigo_unico() == otro.codigo_unico()
            && self.codigo_chat().is_some()
            && self.codigo_chat() == otro.codigo_chat()
            && self.cuando == otro.cuando
    }

    /// Lo que se ensena de un mensaje en una linea.
    ///
    /// Para una nota de voz se prefiere su transcripcion: el texto de un
    /// mensaje de voz suele estar vacio, y ensenar el nombre del fichero de
    /// audio no le dice nada a nadie.
    pub fn resumen(&self) -> String {
        self.resumen_en().into_owned()
    }

    /// [`Mensaje::resumen`] sin copiarlo cuando no hace falta: filtrar el
    /// chat con la lupa lo pide de cada mensaje en cada tecla (Android 0.261,
    /// a04d4640: «sin crear cadenas por mensaje»).
    pub fn resumen_en(&self) -> std::borrow::Cow<'_, str> {
        use std::borrow::Cow;
        if let Some(t) = self.transcripcion.as_ref().filter(|t| !t.trim().is_empty()) {
            return Cow::Borrowed(t);
        }
        if !self.texto.trim().is_empty() {
            if !self.texto.contains("![") {
                return Cow::Borrowed(&self.texto);
            }
            return Cow::Owned(sin_rutas_de_fotos(&self.texto));
        }
        if !self.nombre.trim().is_empty() {
            return Cow::Borrowed(&self.nombre);
        }
        Cow::Borrowed("")
    }
}

/// El texto de una nota con sus fotos (`![alt](pixpin:files/…)`, la nota
/// rica del chat) dichas como «🖼 alt»: en una linea la ruta no le dice
/// nada a nadie y se comeria todo el sitio. Lo demas, tal cual.
pub fn sin_rutas_de_fotos(texto: &str) -> String {
    if !texto.contains("![") {
        return texto.to_string();
    }
    let mut salida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = resto.find("![") {
        salida.push_str(&resto[..i]);
        let tras = &resto[i + 2..];
        let cierre = tras
            .find("](")
            .filter(|&c| !tras[..c].contains('\n'))
            .and_then(|c| Some((c, cierre_del_parentesis(&tras[c + 2..])?)));
        match cierre {
            Some((c, f)) => {
                let alt = tras[..c].split('|').next().unwrap_or_default().trim();
                salida.push_str(if alt.is_empty() { "🖼" } else { "🖼 " });
                salida.push_str(alt);
                resto = &tras[c + 2 + f + 1..];
            }
            None => {
                salida.push_str("![");
                resto = tras;
            }
        }
    }
    salida.push_str(resto);
    salida
}

/// El `)` que cierra la ruta de una foto, contando los que se abren dentro
/// (`C:\Fotos (2)\a.png`), o el de detras del `>` en `<…>`; como
/// `pindesk_ui::nota_rica`, que es quien pinta la nota.
fn cierre_del_parentesis(tras: &str) -> Option<usize> {
    if tras.trim_start().starts_with('<')
        && let Some(g) = tras.find('>')
        && let Some(k) = tras[g..].find(')')
    {
        return Some(g + k);
    }
    let mut nivel = 0usize;
    for (k, c) in tras.char_indices() {
        match c {
            '(' => nivel += 1,
            ')' if nivel == 0 => return Some(k),
            ')' => nivel -= 1,
            '\n' => break,
            _ => {}
        }
    }
    tras.find(')')
}

/// Quien escribe, cuando y en que conversacion: lo que sella un mensaje
/// nacido en este equipo. Van juntos porque siempre viajan juntos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sello {
    /// Milisegundos desde 1970.
    pub cuando: i64,
    /// El siguiente de su conversacion (ver `Cuaderno::siguiente_numero`).
    pub numero: i64,
    /// El codigo de este equipo (`K7Q2`).
    pub aparato: String,
    pub proyecto: String,
}

impl Mensaje {
    /// Una nota escrita aqui, con sus tres codigos ya puestos.
    ///
    /// `numero` es el siguiente de su conversacion (ver
    /// `Cuaderno::siguiente_numero`) y `aparato` el codigo de este equipo:
    /// juntos hacen el codigo de chat (`47·K7Q2`) que ensena PinDesk Android.
    pub fn nota(texto: &str, sello: &Sello) -> Mensaje {
        Mensaje {
            // El id lleva la hora, como en el movil: ordena solo y no choca
            // con los que ya hay.
            id: format!("{}", sello.cuando),
            cuando: sello.cuando,
            clase: Some(Clase::Nota),
            texto: texto.to_string(),
            numero: sello.numero,
            uid: Some(crate::codigos::nuevo()),
            aparato: Some(sello.aparato.clone()),
            proyecto: Some(sello.proyecto.clone()),
            ..Default::default()
        }
    }

    /// Una mini-aplicacion: el documento entero va dentro del mensaje.
    ///
    /// Es el hueco que dejo PinDesk Android para lo que no conoce: ante una
    /// palabra de `miniapp` que no reconoce ensena el texto tal cual, asi que
    /// una hoja de calculo hecha aqui llega al movil sin romperle nada. Por
    /// eso el documento va en `texto` y no en un fichero aparte: un fichero
    /// que el movil no sabe abrir seria un mensaje vacio.
    pub fn miniapp(cual: &str, nombre: &str, documento: &str, sello: &Sello) -> Mensaje {
        Mensaje {
            id: format!("{}", sello.cuando),
            cuando: sello.cuando,
            clase: Some(Clase::MiniApp),
            miniapp: Some(cual.to_string()),
            nombre: nombre.to_string(),
            texto: documento.to_string(),
            numero: sello.numero,
            uid: Some(crate::codigos::nuevo()),
            aparato: Some(sello.aparato.clone()),
            proyecto: Some(sello.proyecto.clone()),
            ..Default::default()
        }
    }

    /// Un mensaje con un fichero dentro del proyecto.
    ///
    /// `ruta` es relativa a la carpeta del proyecto (`archivos/foto.jpg`), no
    /// del escritorio: una ruta absoluta de este equipo no significa nada en
    /// el movil, y el proyecto tiene que poder viajar con sus ficheros.
    pub fn adjunto(clase: Clase, nombre: &str, ruta: &str, bytes: i64, sello: &Sello) -> Mensaje {
        Mensaje {
            id: format!("{}", sello.cuando),
            cuando: sello.cuando,
            clase: Some(clase),
            nombre: nombre.to_string(),
            ruta: Some(ruta.to_string()),
            bytes,
            numero: sello.numero,
            uid: Some(crate::codigos::nuevo()),
            aparato: Some(sello.aparato.clone()),
            proyecto: Some(sello.proyecto.clone()),
            ..Default::default()
        }
    }
}

/// De que clase es un fichero segun su extension. Lo que no se reconoce es
/// un archivo y ya: fingir que un `.xyz` es una imagen solo lleva a que el
/// visor falle al abrirlo.
pub fn clase_de_nombre(nombre: &str) -> Clase {
    let extension = nombre.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    match extension.as_deref() {
        Some("png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "avif") => {
            Clase::Imagen
        }
        Some("m4a" | "mp3" | "ogg" | "opus" | "wav" | "aac" | "flac") => Clase::Voz,
        _ => Clase::Archivo,
    }
}

/// **El nombre de serie de un lienzo nuevo** (21-nov-2026, el usuario: «por
/// que se siguen creando lienzos en Excalidraw? … hicimos un formato
/// unificado de PinDesk para todas las plataformas»). Es el de Android
/// (`NombreDelLienzo.DE_SERIE`): antes el PC le ponia al mensaje el nombre de
/// su fichero (`<id>.excalidraw`), y ese nombre salia en la lista de chats,
/// en el pin y en lo que se mandaba. El fichero de dentro del proyecto sigue
/// en `lienzos/<id>.excalidraw`: esa ruta es la del formato comun (la del
/// `.pindesk` y la sincronizacion con el movil y el Mac), no un nombre que
/// se enseñe. Quien pinta la fila lo traduce («Canvas» en ingles).
pub const NOMBRE_DE_SERIE_DEL_LIENZO: &str = "Lienzo";

/// `nombre` sin la extension del lienzo (`.pindesk`, `.excalidraw` o los
/// `.gz` del almacen), como `NombreDelLienzo.sinExtension` del movil
/// (Android 0.243: `FormatoLienzo.sinExtension`). Ninguna se enseña.
pub fn sin_extension_del_lienzo(nombre: &str) -> &str {
    pindesk_sincro::formato_lienzo::sin_extension(nombre)
}

/// Si `nombre` lleva una extension de lienzo (`.pindesk`, `.excalidraw` o
/// sus `.gz`): el nombre de un fichero de lienzo, no uno puesto a mano.
pub fn es_fichero_de_lienzo_viejo(nombre: &str) -> bool {
    pindesk_sincro::formato_lienzo::tiene_extension(nombre)
}

/// **Si es el nombre de serie de un lienzo** y no uno puesto a mano: vacio,
/// «Lienzo» (el de ahora y el del movil) o el fichero con que lo creaban el
/// PC y el Mac (`<referencia>.excalidraw`, o solo `.excalidraw`). Es la
/// regla de `NombreDelLienzo.esDeSerie` de Android.
pub fn es_nombre_de_serie_del_lienzo(nombre: &str, referencia: Option<&str>) -> bool {
    let n = nombre.trim();
    if n.is_empty() || n == NOMBRE_DE_SERIE_DEL_LIENZO {
        return true;
    }
    if !es_fichero_de_lienzo_viejo(n) {
        return false;
    }
    let base = sin_extension_del_lienzo(n);
    base.is_empty() || Some(base) == referencia
}

/// El cerrojo de los cuadernos: todo lo que escribe en un `guardados.jsonl`
/// lo toma mientras escribe.
///
/// Hace falta porque reescribir (leer entero, cambiar, renombrar encima)
/// y anadir al final se hacen desde hilos distintos —el chat, el editor de
/// notas, los recordatorios, lo que llega del movil—: una linea anadida
/// entre la lectura y el renombrado de otro hilo desaparecia sin aviso. Uno
/// solo para todos los cuadernos, porque escribir es raro y corto y asi no
/// hay que llevar la cuenta de carpetas. Un hilo que murio con el cerrojo
/// tomado no deja a los demas sin poder guardar: se sigue con el.
pub fn cerrojo() -> std::sync::MutexGuard<'static, ()> {
    static CERROJO: std::sync::Mutex<()> = std::sync::Mutex::new(());
    CERROJO.lock().unwrap_or_else(|e| e.into_inner())
}

/// Anade un mensaje al cuaderno de una carpeta: **una linea al final**, sin
/// releer ni reescribir nada. Guardar cuesta lo mismo con diez mensajes que
/// con diez mil, y un corte a mitad se lleva ese mensaje y no el cuaderno.
///
/// **Bajado al disco** (paso 0 del almacen de Android, 13-dic-2026): con
/// `pindesk_sistema::duradero::anadir`, que agrupa las rafagas (un mensaje
/// suelto va al disco enseguida; muchos seguidos, un `fsync` cada 300 ms).
pub fn anadir(carpeta: &std::path::Path, m: &Mensaje) -> std::io::Result<()> {
    let _cerrojo = cerrojo();
    std::fs::create_dir_all(carpeta)?;
    let mut linea = serde_json::to_string(m).map_err(std::io::Error::other)?;
    // El salto va DESPUES de la linea: si el fichero se corta, lo roto es lo
    // ultimo y lo anterior sigue entero.
    linea.push('\n');
    pindesk_sistema::duradero::anadir(&carpeta.join("guardados.jsonl"), linea.as_bytes())?;
    apuntar_en_el_diario(carpeta);
    Ok(())
}

/// **Apunta en el diario de sincronizar que el cuaderno de `carpeta` se
/// escribio** (27-oct-2026, `MensajesStore` de Android): despues de
/// escribirlo, con su huella. Asi la vuelta siguiente sabe que este chat
/// cambio sin mirar los demas. Solo para la carpeta de un chat
/// (`<raiz>/proyectos/<ficha>`); apuntar nunca falla ni para a quien
/// guarda.
pub fn apuntar_en_el_diario(carpeta: &std::path::Path) {
    let Some(id) = carpeta.file_name().map(|n| n.to_string_lossy().to_string()) else {
        return;
    };
    let Some(proyectos) = carpeta.parent() else {
        return;
    };
    if proyectos.file_name().is_none_or(|n| n != "proyectos") {
        return;
    }
    let Some(raiz) = proyectos.parent() else {
        return;
    };
    pindesk_sincro::diario::Diario::de(raiz).archivo(&format!("proyectos/{id}/guardados.jsonl"));
}

/// La linea que [`anadir`] escribiria para `m`, sin escribirla: quien tiene
/// mensajes enormes (una tabla de un Excel) la prepara en otro hilo y luego
/// solo la pega con [`anadir_lineas`].
pub fn linea_de(m: &Mensaje) -> std::io::Result<String> {
    serde_json::to_string(m).map_err(std::io::Error::other)
}

/// Anade varias lineas ya hechas con [`linea_de`], de una sola escritura.
pub fn anadir_lineas(carpeta: &std::path::Path, lineas: &[String]) -> std::io::Result<()> {
    let _cerrojo = cerrojo();
    std::fs::create_dir_all(carpeta)?;
    let mut todo = String::with_capacity(lineas.iter().map(|l| l.len() + 1).sum());
    for l in lineas {
        todo.push_str(l);
        todo.push('\n');
    }
    pindesk_sistema::duradero::anadir(&carpeta.join("guardados.jsonl"), todo.as_bytes())?;
    apuntar_en_el_diario(carpeta);
    Ok(())
}

/// Cambia un mensaje que ya estaba escrito, dejando el resto del fichero como
/// estaba. Devuelve si lo encontro.
///
/// Es lo contrario de [`anadir`] y cuesta lo que el cuaderno entero, asi que
/// solo se usa para lo que de verdad se edita en el sitio: el documento de
/// una mini-aplicacion —una tabla, por ejemplo—, que ES el texto del mensaje.
/// Un mensaje nuevo por cada tecla convertiria la conversacion en un diario
/// de pulsaciones.
///
/// **Las lineas que no se entienden se copian tal cual**, sin tocarlas: una
/// version mas nueva del movil puede escribir cosas que aqui no se leen, y
/// reescribir el fichero no puede ser la forma de perderlas. Se escribe a un
/// temporal y se renombra: un corte a mitad deja el cuaderno anterior entero.
pub fn reemplazar(carpeta: &std::path::Path, m: &Mensaje) -> std::io::Result<bool> {
    let _cerrojo = cerrojo();
    let fichero = carpeta.join("guardados.jsonl");
    let texto = std::fs::read_to_string(&fichero)?;
    reescribir_con_el(&fichero, &texto, m)
}

/// Lee el mensaje `id`, deja que `cambio` lo toque y, si dice que cambio,
/// lo reescribe: **todo con el cerrojo tomado**, para que nadie escriba en
/// medio. Es lo que necesita quien edita un mensaje desde fuera del chat
/// (la lista de tareas sacada a la pantalla): leer, cambiar y guardar por
/// separado perderia lo que el chat guardase entre medias.
///
/// Devuelve el mensaje como quedo, o `None` si ya no esta (se borro). Un
/// `cambio` que devuelve `false` no reescribe nada. `cambio` no puede tocar
/// el cuaderno: el cerrojo no es reentrante.
pub fn cambiar(
    carpeta: &std::path::Path,
    id: &str,
    cambio: impl FnOnce(&mut Mensaje) -> bool,
) -> std::io::Result<Option<Mensaje>> {
    let _cerrojo = cerrojo();
    let fichero = carpeta.join("guardados.jsonl");
    let texto = std::fs::read_to_string(&fichero)?;
    let Some(mut m) = texto
        .lines()
        .filter(|l| puede_ser_suya(l, id))
        .filter_map(|l| serde_json::from_str::<Mensaje>(l).ok())
        .find(|m| m.id == id)
    else {
        return Ok(None);
    };
    if cambio(&mut m) {
        reescribir_con_el(&fichero, &texto, &m)?;
    }
    Ok(Some(m))
}

/// Quita del cuaderno los mensajes cuyo `id` este en `ids` y devuelve los
/// que quito, tal como estaban: quien borra tiene que dejar su marca de
/// borrado con ellos (`vista::anotar_borrados`), o la siguiente vuelta de
/// sincronizar los traeria otra vez del otro aparato.
///
/// Es lo mismo que hace el chat al borrar (`quitar_del_cuaderno`) y la ficha
/// de una leccion: lo que no se entiende se copia tal cual —borrar no puede
/// ser la forma de perder lo que escribio una version mas nueva del movil—
/// y se escribe a un temporal que se renombra, con el cerrojo tomado.
pub fn quitar(
    carpeta: &std::path::Path,
    ids: &std::collections::BTreeSet<String>,
) -> std::io::Result<Vec<Mensaje>> {
    let _cerrojo = cerrojo();
    let fichero = carpeta.join("guardados.jsonl");
    let texto = std::fs::read_to_string(&fichero)?;
    let mut salida = String::with_capacity(texto.len());
    let mut quitados = Vec::new();
    for linea in texto.lines() {
        match serde_json::from_str::<Mensaje>(linea) {
            Ok(m) if ids.contains(&m.id) => quitados.push(m),
            _ => {
                salida.push_str(linea);
                salida.push('\n');
            }
        }
    }
    if !quitados.is_empty() {
        // Entero o nada y bajado al disco (`duradero`).
        pindesk_sistema::duradero::escribir(&fichero, salida.as_bytes())?;
        apuntar_en_el_diario(carpeta);
    }
    Ok(quitados)
}

/// El cuaderno `texto` con la linea de `m` cambiada por la nueva, escrito en
/// `fichero`. Quien llama tiene el cerrojo.
fn reescribir_con_el(fichero: &std::path::Path, texto: &str, m: &Mensaje) -> std::io::Result<bool> {
    let nueva = serde_json::to_string(m).map_err(std::io::Error::other)?;
    let suya = |linea: &str| {
        puede_ser_suya(linea, &m.id)
            && serde_json::from_str::<Mensaje>(linea).is_ok_and(|otro| otro.id == m.id)
    };
    if !texto.lines().any(suya) {
        return Ok(false);
    }
    // Linea a linea por un bufer (Android 0.261, 7b9dc860): antes se juntaba
    // el chat entero en otra cadena —tantos megas como el fichero— para
    // escribirla despues, y el asistente lo reescribe cada dos segundos
    // mientras contesta. Mismos bytes en el fichero.
    // Entero o nada y bajado al disco (`duradero`, paso 0 del almacen).
    pindesk_sistema::duradero::escribir_con(fichero, |w| {
        for linea in texto.lines() {
            w.write_all(if suya(linea) { &nueva } else { linea }.as_bytes())?;
            w.write_all(b"\n")?;
        }
        Ok(())
    })?;
    if let Some(carpeta) = fichero.parent() {
        apuntar_en_el_diario(carpeta);
    }
    Ok(true)
}

/// **Si la linea puede ser la del mensaje `id`** sin leerla entera
/// (rendimiento, 8-nov-2026): el asistente reescribe su respuesta cada dos
/// segundos, y entender con `serde` las mil lineas del cuaderno para dar con
/// una era lo caro. La linea del mensaje lleva su id escrito tal cual, salvo
/// que el JSON lo escapase: con un id que se escribe sin escapes, una linea
/// sin el id (y sin ningun `\u`) no es la suya. Ante la duda, `true`: se lee.
fn puede_ser_suya(linea: &str, id: &str) -> bool {
    let sin_escapes = !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\' && b != b'/');
    !sin_escapes || linea.contains(id) || linea.contains("\\u")
}

/// **Hasta donde se leyo un cuaderno** ([`Cuaderno::leer_desde`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marca {
    /// Los bytes leidos, hasta el ultimo salto de linea.
    pub largo: u64,
    /// Lo que media el fichero entonces, y su fecha: si los dos siguen
    /// igual, no hay nada nuevo.
    pub total: u64,
    pub fecha: Option<std::time::SystemTime>,
    /// La huella de los `largo` bytes leidos: si lo de antes de la marca ya
    /// no da la misma, alguien lo reescribio.
    huella: u64,
    /// Si lo leido acababa en su salto de linea: si no, la siguiente vez
    /// se lee entero.
    completa: bool,
}

/// Lo que dio [`Cuaderno::leer_desde`].
#[derive(Debug, Clone)]
pub enum Lectura {
    /// Se leyo entero: esto es todo el cuaderno.
    Entera(Cuaderno),
    /// Solo lo anadido desde la marca: lo de antes sigue igual y esto va
    /// detras (con sus propias lineas rotas).
    Anadida(Cuaderno),
    /// Nada cambio desde la marca.
    Igual,
}

/// Desde cuantos bytes se reparte la lectura de un cuaderno en hilos: unos
/// 8000 mensajes (`medir_lectura`: 1 MB son ~2 ms en un hilo; por debajo,
/// lanzar hilos cuesta mas de lo que ahorra).
pub const PARALELO_DESDE: usize = 4 * 1024 * 1024;
/// Con cuantos nucleos como minimo se reparte (Android aff52793: con 4
/// ocupados, repartir salio a veces mas lento que uno).
pub const NUCLEOS_PARA_REPARTIR: usize = 6;

/// `texto` en `n` trozos de largo parecido, cada uno acabado en un salto de
/// linea (el ultimo, donde acabe). Ninguna linea queda partida.
fn partir_por_lineas(texto: &str, n: usize) -> Vec<&str> {
    let mut trozos = Vec::with_capacity(n);
    let paso = texto.len() / n.max(1) + 1;
    let mut desde = 0;
    while desde < texto.len() {
        let tope = (desde + paso).min(texto.len());
        let hasta = match texto.as_bytes()[tope..].iter().position(|&b| b == b'\n') {
            Some(k) => tope + k + 1,
            None => texto.len(),
        };
        trozos.push(&texto[desde..hasta]);
        desde = hasta;
    }
    trozos
}

/// Un cuaderno leido.
#[derive(Debug, Clone, Default)]
pub struct Cuaderno {
    pub mensajes: Vec<Mensaje>,
    /// Cuantas lineas no se pudieron entender.
    ///
    /// Se cuentan y se ensenan en vez de callarlas: si un cuaderno de mil
    /// mensajes ensena novecientos, el usuario tiene que enterarse de que
    /// faltan cien y no creer que nunca existieron.
    pub lineas_rotas: usize,
}

/// **Rescata una linea con una clave repetida** (27-oct-2026): las fotos y
/// los clips de la camara de la reunion presencial se escribieron un dia con
/// `origen: "camara"` en `resto`, y `origen` ya es un campo del mensaje: la
/// linea salia con `"origen"` dos veces y no se leia (el mensaje se perdia
/// del chat). Leida como JSON suelto gana la ultima, la de `resto`; si es
/// una de las fuentes de la camara, vuelve a su sitio (`resto.fuente`, ver
/// `presencial::FUENTE`) y el campo del mensaje queda como estaba, vacio.
fn rescatar(linea: &str) -> serde_json::Result<Mensaje> {
    let v: serde_json::Value = serde_json::from_str(linea)?;
    let mut m: Mensaje = serde_json::from_value(v)?;
    if let Some(f) = m
        .origen
        .take_if(|o| o == crate::presencial::DE_CAMARA || o == crate::presencial::DEL_MOVIL)
    {
        m.resto.insert(
            crate::presencial::FUENTE.into(),
            serde_json::Value::String(f),
        );
    }
    Ok(m)
}

impl Cuaderno {
    /// Lee un cuaderno de su texto.
    ///
    /// Nunca falla: un cuaderno es una lista de lineas independientes, y la
    /// unica respuesta razonable a una linea rota es saltarsela.
    ///
    /// **Un cuaderno grande, en varios hilos** (Android ee3f274b y
    /// aff52793, 10-dic-2026): pasado [`PARALELO_DESDE`] y con
    /// [`NUCLEOS_PARA_REPARTIR`] o mas, se parte por lineas en trozos que se
    /// entienden a la vez y se juntan en su orden: la misma lista y las mismas
    /// lineas rotas que de una vez (`medir_lectura` lo mide; con pocos
    /// nucleos repartir sale a veces mas lento, como en el movil).
    pub fn leer(texto: &str) -> Cuaderno {
        let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get());
        if texto.len() >= PARALELO_DESDE && nucleos >= NUCLEOS_PARA_REPARTIR {
            return Cuaderno::leer_en(texto, nucleos.min(8));
        }
        Cuaderno::leer_seguido(texto)
    }

    /// [`Cuaderno::leer`] repartido en `hilos` trozos (cortados en un salto
    /// de linea), juntado en su orden.
    pub fn leer_en(texto: &str, hilos: usize) -> Cuaderno {
        let trozos = partir_por_lineas(texto, hilos.max(1));
        if trozos.len() < 2 {
            return Cuaderno::leer_seguido(texto);
        }
        let leidos: Vec<Cuaderno> = std::thread::scope(|s| {
            let hechos: Vec<_> = trozos
                .iter()
                .map(|t| s.spawn(move || Cuaderno::leer_seguido(t)))
                .collect();
            hechos
                .into_iter()
                .map(|h| h.join().unwrap_or_default())
                .collect()
        });
        let mut c = Cuaderno {
            mensajes: Vec::with_capacity(leidos.iter().map(|c| c.mensajes.len()).sum()),
            lineas_rotas: 0,
        };
        for l in leidos {
            c.mensajes.extend(l.mensajes);
            c.lineas_rotas += l.lineas_rotas;
        }
        c
    }

    /// De una vez, en este hilo.
    fn leer_seguido(texto: &str) -> Cuaderno {
        let mut mensajes = Vec::new();
        let mut lineas_rotas = 0;
        for linea in texto.lines() {
            if linea.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Mensaje>(linea).or_else(|_| rescatar(linea)) {
                Ok(m) => mensajes.push(m),
                Err(_) => lineas_rotas += 1,
            }
        }
        Cuaderno {
            mensajes,
            lineas_rotas,
        }
    }

    /// Lee el `guardados.jsonl` de una carpeta.
    pub fn leer_de(carpeta: &std::path::Path) -> std::io::Result<Cuaderno> {
        let texto = std::fs::read_to_string(carpeta.join("guardados.jsonl"))?;
        Ok(Cuaderno::leer(&texto))
    }

    /// **Entiende solo lo que se anadio** al `guardados.jsonl` de una
    /// carpeta desde la `marca` de la ultima lectura (P3, rendimiento,
    /// 9-nov-2026). El cuaderno se escribe anadiendo lineas al final, y
    /// entender el JSON de todas las lineas tras cada sincronizacion era lo
    /// caro de un chat de miles de mensajes.
    ///
    /// - Con el mismo largo y la misma fecha, nada cambio y no se lee nada
    ///   ([`Lectura::Igual`]): lo normal cuando la sincronizacion trajo
    ///   cosas de otros chats.
    /// - Si lo de antes de la marca sigue siendo lo mismo, solo las lineas
    ///   nuevas ([`Lectura::Anadida`]): con lo leido antes dan lo mismo que
    ///   leerlo entero.
    /// - Sin marca, si el fichero encogio o si lo de antes cambio (alguien
    ///   reescribio una linea: `reemplazar`, `quitar`, una sincronizacion
    ///   que mezcla), entero ([`Lectura::Entera`]).
    ///
    /// Lo de antes se comprueba entero, por su huella: leer los bytes del
    /// fichero es lo barato (acaba de escribirse y esta en la cache del
    /// sistema); una comprobacion por muestras se dejaria escapar una linea
    /// vieja cambiada por otra del mismo largo (una casilla marcada en el
    /// movil) que llegase junto con mensajes nuevos.
    ///
    /// Una ultima linea sin su salto (se esta escribiendo) no se cuenta como
    /// leida: la siguiente vez se lee entero.
    pub fn leer_desde(
        carpeta: &std::path::Path,
        marca: Option<&Marca>,
    ) -> std::io::Result<(Lectura, Marca)> {
        use std::hash::Hasher;
        let ruta = carpeta.join("guardados.jsonl");
        let meta = std::fs::metadata(&ruta)?;
        let fecha = meta.modified().ok();
        let marca = marca.filter(|m| m.completa);
        if let Some(m) = marca
            && meta.len() == m.total
            && fecha.is_some()
            && fecha == m.fecha
        {
            return Ok((Lectura::Igual, m.clone()));
        }
        let texto = std::fs::read_to_string(&ruta)?;
        let leido = texto.rfind('\n').map_or(0, |i| i + 1);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // Lo de antes, si sigue igual: desde donde se entiende.
        let mut desde = None;
        if let Some(m) = marca
            && let Ok(largo) = usize::try_from(m.largo)
            && largo <= leido
        {
            h.write(&texto.as_bytes()[..largo]);
            if h.finish() == m.huella {
                desde = Some(largo);
            }
            // La huella de la marca nueva sigue desde ahi (la misma que la
            // de los `leido` bytes de una vez).
            h.write(&texto.as_bytes()[largo..leido]);
        } else {
            h.write(&texto.as_bytes()[..leido]);
        }
        let nueva = Marca {
            largo: leido as u64,
            total: texto.len() as u64,
            fecha,
            huella: h.finish(),
            completa: leido == texto.len(),
        };
        let lectura = match desde {
            Some(largo) => Lectura::Anadida(Cuaderno::leer(&texto[largo..leido])),
            None => Lectura::Entera(Cuaderno::leer(&texto)),
        };
        Ok((lectura, nueva))
    }

    /// El numero que le toca al siguiente mensaje de una conversacion.
    ///
    /// Se mira el mayor y se suma uno, en vez de contar cuantos hay: un
    /// mensaje borrado dejaria hueco y dos mensajes distintos acabarian con
    /// el mismo numero, que es justo lo que los tres codigos evitan.
    pub fn siguiente_numero(&self, proyecto: Option<&str>) -> i64 {
        self.de_conversacion(proyecto)
            .iter()
            .map(|m| m.numero)
            .max()
            .unwrap_or(0)
            + 1
    }

    /// Los mensajes de una seccion, en el orden en que estan.
    ///
    /// Las secciones son las de PinDesk Android. Dos criterios que no son
    /// evidentes: el BUZON es un aparte y no sale en «todo» (es donde caducan
    /// cosas a los siete dias), y una PAGINA de plano cuenta como archivo,
    /// porque quien busca un plano lo busca ahi y no le importa de que clase
    /// es por dentro.
    pub fn de_seccion(&self, seccion: Seccion) -> Vec<&Mensaje> {
        indices_de_seccion(&self.mensajes, seccion)
            .into_iter()
            .map(|n| &self.mensajes[n])
            .collect()
    }

    /// Los mensajes de una conversacion. `None` es la general.
    pub fn de_conversacion(&self, proyecto: Option<&str>) -> Vec<&Mensaje> {
        self.mensajes
            .iter()
            .filter(|m| m.proyecto.as_deref() == proyecto)
            .collect()
    }
}

/// El principio del id de los **mensajes de sistema** (14-oct-2026): los
/// ARCHIVO fijos del chat «Asistente» que hacen viajar ficheros entre los
/// aparatos propios (`auto-letra-*`, `auto-figuras`,
/// `auto-automatizaciones`). Existen y se sincronizan como cualquier otro,
/// pero no son conversacion: no salen como burbujas, ni en las secciones,
/// ni en la vista previa de la lista.
pub const PREFIJO_DE_SISTEMA: &str = "auto-";

/// **El filtro unico de los mensajes de sistema**: por su id, nunca por lo
/// que dicen (una nota cuyo texto empieza por «auto-» es una nota).
pub fn es_de_sistema(m: &Mensaje) -> bool {
    m.id.starts_with(PREFIJO_DE_SISTEMA)
}

/// Cuanto aguanta algo en el buzon antes de irse solo, en dias.
///
/// Era la semana de `DIAS_DEL_BUZON` de `Mensajes.kt`; el dueno lo pidio
/// corto (21-nov-2026: «que lo reduzcas a 2 o 3 dias, sale como una semana,
/// es excesivo»). No es parte del cable: cada aparato limpia su buzon con
/// su plazo, pero la marca de borrado que deja el PC al limpiar viaja, asi
/// que con el PC en el grupo lo del buzon se va de todos a los 3 dias
/// aunque el movil aun diga 7 en su «llego → se va».
pub const DIAS_DEL_BUZON: i64 = 3;

/// Cuando se va del buzon algo que llego en `cuando` (milisegundos UTC):
/// la fecha de la derecha de «19 nov → 22 nov».
pub fn se_va_el(cuando: i64) -> i64 {
    cuando.saturating_add(DIAS_DEL_BUZON * 86_400_000)
}

/// **Cuando se va `m` del buzon, si se va** (milisegundos UTC): la fecha
/// en rojo de su pie, y la misma que mira quien limpia ([caducado]). Una
/// sola regla para las dos cosas: el pie no puede prometer una fecha que la
/// limpieza no va a cumplir.
///
/// Lo que no esta en el buzon no se va; **lo fijado tampoco** (`caducados`
/// de `Mensajes.kt`: `it.enBuzon && !it.fijado && it.cuando < limite`, «lo
/// fijado y lo que se rescato no caducan nunca: eso ya lo decidio
/// alguien»). Por eso lo fijado del buzon no lleva «→ fecha» (29-nov-2026,
/// el dueno: «notas tesis.html», fijado, seguia con su «20 sep → 23 sep» en
/// rojo dos meses despues, y parecia que la limpieza no funcionaba).
pub fn se_va_del_buzon(m: &Mensaje) -> Option<i64> {
    (m.en_buzon && !m.fijado).then(|| se_va_el(m.cuando))
}

/// **Si `m` ya se fue del buzon** a la hora `ahora` (`caducados` de
/// `Mensajes.kt`): esta en el buzon, no se fijo y su plazo ya paso. Lo
/// fijado y lo rescatado no caducan nunca: eso ya lo decidio alguien.
pub fn caducado(m: &Mensaje, ahora: i64) -> bool {
    se_va_del_buzon(m).is_some_and(|t| t < ahora)
}

/// **El fijado de la barra de arriba del chat**: el ultimo fijado que no
/// esta en el buzon (`MensajesActivity.kt`, la barra de fijados:
/// `deEsteChat.filter { it.fijado && !it.enBuzon }`). Lo del buzon esta ahi
/// para decidir si se queda; hasta rescatarlo no es del chat.
pub fn ultimo_fijado(mensajes: &[Mensaje]) -> Option<usize> {
    mensajes.iter().rposition(|m| m.fijado && !m.en_buzon)
}

/// **Los del buzon que ya han caducado** (`caducados` de `Mensajes.kt`).
///
/// El movil los quita al abrir el chat, con su marca de borrado, y el PC
/// no los quitaba nunca (21-nov-2026, el dueno: «el APK que borre en mi
/// celular todavia aparece aqui, con fecha de eliminacion, 19/26 de
/// noviembre»): lo del buzon se quedaba en el PC para siempre con su
/// «llego → se va» aunque ya se hubiera ido de todos los demas aparatos.
/// Ver `vista::limpiar_el_buzon`.
pub fn caducados(mensajes: &[Mensaje], ahora: i64) -> Vec<&Mensaje> {
    mensajes.iter().filter(|m| caducado(m, ahora)).collect()
}

/// QUE mensajes son de una seccion, por su posicion en la lista.
///
/// Va aparte de `Cuaderno::de_seccion` porque quien pinta necesita el numero
/// y no solo el mensaje: con el llega a lo que guarda en paralelo —el lienzo
/// ya leido de cada dibujo, por ejemplo— sin tener que buscarlo.
///
/// Es una funcion libre y no un metodo para poder llamarla con un
/// `&[Mensaje]` prestado: el panel la usa en cada fotograma, y montar un
/// `Cuaderno` solo para preguntar obliga a clonar la conversacion entera.
pub fn indices_de_seccion(mensajes: &[Mensaje], seccion: Seccion) -> Vec<usize> {
    mensajes
        .iter()
        .enumerate()
        .filter(|(_, m)| esta_en_seccion(m, seccion))
        .map(|(n, _)| n)
        .collect()
}

/// **Si `m` sale en `seccion`**: la regla de [`indices_de_seccion`] para un
/// mensaje suelto, sin montar listas (Android 2fe381f8, matematica de los
/// algoritmos). La busqueda en todos los chats lo pregunta por cada mensaje
/// y por cada pestana.
pub fn esta_en_seccion(m: &Mensaje, seccion: Seccion) -> bool {
    if es_de_sistema(m) {
        return false;
    }
    if m.en_buzon {
        return seccion == Seccion::Buzon;
    }
    match seccion {
        // La galeria son las HOJAS del proyecto, como la pantalla de
        // proyectos de Android. Quien tiene el `proyecto.json` a mano
        // filtra ademas por el codigo unico de cada hoja, que es
        // exacto; aqui se hace lo que se puede sin el: las clases que
        // una hoja produce. Un archivo suelto o una nota de voz no
        // son hojas y no salen.
        Seccion::Galeria => matches!(m.clase, Some(Clase::Dibujo | Clase::Pagina)),
        Seccion::Todo => true,
        Seccion::Buzon => false,
        Seccion::Fijados => m.fijado,
        Seccion::Fotos => m.clase == Some(Clase::Imagen) && !es_video(m),
        Seccion::Videos => es_video(m),
        Seccion::Enlaces => tiene_enlace(&m.texto),
        // Las cuatro que pone Android en esta seccion
        // (`Seccion.ARCHIVOS` en `Mensajes.kt`): lo que se abre
        // aparte. Una pagina de plano, un acceso a otro proyecto y
        // una mini-aplicacion se buscan aqui, y quien las busca no
        // piensa en de que clase son por dentro.
        Seccion::Archivos => {
            matches!(
                m.clase,
                Some(Clase::Archivo | Clase::Pagina | Clase::Proyecto | Clase::MiniApp)
            ) && !es_video(m)
        }
        Seccion::Voz => m.clase == Some(Clase::Voz),
        Seccion::Dibujos => m.clase == Some(Clase::Dibujo),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DIA: i64 = 86_400_000;

    /// [`tiene_enlace`] como era antes de Android 2fe381f8: sin el descarte
    /// barato.
    fn tiene_enlace_de_antes(texto: &str) -> bool {
        texto.split_whitespace().any(|palabra| {
            let p = palabra
                .trim_start_matches(['(', '[', '<', '«', '"', '\''])
                .to_ascii_lowercase();
            let sin = ["https://", "http://", "www."]
                .iter()
                .find_map(|i| p.strip_prefix(i));
            sin.is_some_and(|resto| {
                let servidor = resto.split(['/', '?', '#']).next().unwrap_or("");
                let servidor =
                    servidor.trim_end_matches(['.', ',', ';', ':', ')', ']', '>', '»', '"']);
                servidor.contains('.') && !servidor.starts_with('.')
            })
        })
    }

    /// Android 2fe381f8: con el descarte barato, `tiene_enlace` responde lo
    /// mismo. Textos al azar (semilla fija) hechos de trozos que rozan la
    /// regla: barras, `www` en mayusculas, signos delante, puntos al final.
    #[test]
    fn tiene_enlace_con_descarte_barato_da_lo_mismo_que_antes() {
        const TROZOS: [&str; 22] = [
            "http://", "HTTPS://", "https:/", "//", "www.", "WwW.", "www", "w.", "ejemplo", ".com",
            ".", "/ruta", "?q=1", "#a", " ", "\n", "(", "«", "»", ")", "ñandú", "x",
        ];
        let mut semilla = 2026u64;
        let mut azar = |n: usize| {
            semilla = semilla
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (semilla >> 33) as usize % n.max(1)
        };
        let mut con_enlace = 0;
        for _ in 0..20_000 {
            let piezas = azar(9);
            let texto: String = (0..piezas).map(|_| TROZOS[azar(TROZOS.len())]).collect();
            let antes = tiene_enlace_de_antes(&texto);
            assert_eq!(tiene_enlace(&texto), antes, "{texto:?}");
            con_enlace += usize::from(antes);
        }
        assert!(
            con_enlace > 100,
            "la prueba tiene que ver enlaces: {con_enlace}"
        );
    }

    /// 21-nov-2026: los lienzos nuevos se llaman «Lienzo», como en el movil,
    /// y los nombres de antes (`<id>.excalidraw`) se siguen reconociendo.
    #[test]
    fn el_nombre_de_serie_del_lienzo_es_el_del_movil_y_lee_el_de_antes() {
        let r = Some("k7q2m9x3ab");
        assert!(es_nombre_de_serie_del_lienzo("Lienzo", r));
        assert!(es_nombre_de_serie_del_lienzo("  ", r));
        assert!(es_nombre_de_serie_del_lienzo("k7q2m9x3ab.excalidraw", r));
        assert!(es_nombre_de_serie_del_lienzo(".excalidraw", None));
        assert!(es_nombre_de_serie_del_lienzo(
            "K7Q2M9X3AB.EXCALIDRAW",
            Some("K7Q2M9X3AB")
        ));
        // Puestos a mano: se respetan.
        assert!(!es_nombre_de_serie_del_lienzo("Planta baja", r));
        assert!(!es_nombre_de_serie_del_lienzo("Planta.excalidraw", r));
        assert_eq!(sin_extension_del_lienzo("Planta.excalidraw"), "Planta");
        assert_eq!(sin_extension_del_lienzo("a.excalidraw.gz"), "a");
        // Android 0.243: el mensaje `DIBUJO` de un PC nuevo, `<codigo>.pindesk`.
        assert!(es_nombre_de_serie_del_lienzo("k7q2m9x3ab.pindesk", r));
        assert_eq!(sin_extension_del_lienzo("Planta.pindesk"), "Planta");
        assert_eq!(sin_extension_del_lienzo("Plano.pdf"), "Plano.pdf");
        assert!(es_fichero_de_lienzo_viejo("x.Excalidraw"));
        assert!(!es_fichero_de_lienzo_viejo("Lienzo"));
        // Un nombre con letras de varios bytes no rompe el corte.
        assert_eq!(sin_extension_del_lienzo("ñandú"), "ñandú");
    }

    fn del_buzon(id: &str, cuando: i64) -> Mensaje {
        Mensaje {
            id: id.into(),
            cuando,
            clase: Some(Clase::Archivo),
            nombre: format!("{id}.apk"),
            en_buzon: true,
            ..Mensaje::default()
        }
    }

    /// El caso del dueno: un APK que llego al buzon el 19 sale «19 nov →
    /// 22 nov» (3 dias, no la semana de antes) y el 22 pasado ya no esta.
    #[test]
    fn lo_del_buzon_caduca_a_los_tres_dias() {
        let llego = 1_795_046_400_000; // 19-nov-2026, 00:00 UTC
        assert_eq!(DIAS_DEL_BUZON, 3);
        assert_eq!(se_va_el(llego), llego + 3 * DIA);
        let apk = del_buzon("apk", llego);
        assert!(!caducado(&apk, llego + 2 * DIA), "el 21 aun no");
        assert!(!caducado(&apk, se_va_el(llego)), "el mismo 22 tampoco");
        assert!(caducado(&apk, se_va_el(llego) + 1), "pasado el 22, si");
        // Caso negativo: lo que la semana de antes aun guardaba (5 dias) ya
        // se ha ido.
        assert!(caducado(&apk, llego + 5 * DIA));
        // Casos negativos: lo fijado, lo rescatado y lo que no es del buzon
        // no caducan nunca, por viejo que sea.
        let mut fijado = del_buzon("fijado", 0);
        fijado.fijado = true;
        let mut rescatado = del_buzon("rescatado", 0);
        rescatado.en_buzon = false;
        let lejos = llego + 365 * DIA;
        for m in [&fijado, &rescatado] {
            assert!(!caducado(m, lejos), "{}", m.id);
        }
        let todos = [apk.clone(), fijado, rescatado, del_buzon("nuevo", lejos)];
        let idos: Vec<&str> = caducados(&todos, lejos)
            .iter()
            .map(|m| m.id.as_str())
            .collect();
        assert_eq!(idos, ["apk"]);
        assert!(caducados(&todos, llego).is_empty());
    }

    /// **El pie y la limpieza dicen lo mismo**: lo que lleva «→ fecha» se va
    /// pasada esa fecha, y lo que se queda (fijado, rescatado) no la lleva.
    /// El caso del dueno: «notas tesis.html», del buzon y fijado, salia el
    /// 29 de noviembre con «20 sep → 23 sep» en rojo y no se iba nunca.
    #[test]
    fn el_pie_del_buzon_y_la_limpieza_dicen_lo_mismo() {
        let llego = 1_789_862_400_000; // 20-sep-2026, 00:00 UTC
        let hoy = 1_795_910_400_000; // 29-nov-2026, 00:00 UTC
        let mut tesis = del_buzon("tesis", llego);
        tesis.fijado = true;
        let viejo = del_buzon("viejo", llego);
        let tareas = del_buzon("tareas", hoy - 2 * DIA); // 27 nov → 30 nov
        let mut rescatado = del_buzon("rescatado", llego);
        rescatado.en_buzon = false;
        assert_eq!(se_va_del_buzon(&tesis), None, "lo fijado no se va");
        assert!(!caducado(&tesis, hoy));
        assert_eq!(se_va_del_buzon(&viejo), Some(llego + 3 * DIA));
        assert!(caducado(&viejo, hoy));
        assert_eq!(se_va_del_buzon(&tareas), Some(hoy + DIA));
        assert!(!caducado(&tareas, hoy), "aun le queda un dia");
        assert_eq!(se_va_del_buzon(&rescatado), None);
        for m in [&tesis, &viejo, &tareas, &rescatado] {
            for ahora in [llego, hoy, hoy + 10 * DIA] {
                assert_eq!(
                    caducado(m, ahora),
                    se_va_del_buzon(m).is_some_and(|t| t < ahora),
                    "{} a {ahora}",
                    m.id
                );
            }
        }
    }

    /// La barra de fijados no ensena lo del buzon (Android: `fijado &&
    /// !enBuzon`): el ultimo fijado de fuera del buzon manda.
    #[test]
    fn la_barra_de_fijados_no_ensena_lo_del_buzon() {
        let mut fuera = del_buzon("fuera", 1);
        fuera.en_buzon = false;
        fuera.fijado = true;
        let mut dentro = del_buzon("dentro", 2);
        dentro.fijado = true;
        let suelto = Mensaje {
            id: "suelto".into(),
            cuando: 3,
            ..Mensaje::default()
        };
        assert_eq!(ultimo_fijado(&[fuera, dentro.clone(), suelto]), Some(0));
        // Casos negativos: solo lo del buzon, o nada fijado.
        assert_eq!(ultimo_fijado(std::slice::from_ref(&dentro)), None);
        assert_eq!(ultimo_fijado(&[]), None);
    }

    fn carpeta_temporal(etiqueta: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("pixpin-cuaderno-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn anadir_mientras_otro_hilo_reemplaza_no_pierde_ningun_mensaje() {
        let d = carpeta_temporal("a-la-vez");
        let mut fijo = Mensaje::nota("se edita", &sello(1, 1));
        fijo.id = "fijo".into();
        anadir(&d, &fijo).unwrap();
        let hecho = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let editor = {
            let (d, hecho, mut fijo) = (d.clone(), hecho.clone(), fijo.clone());
            std::thread::spawn(move || {
                let mut n = 0;
                while !hecho.load(std::sync::atomic::Ordering::Relaxed) {
                    n += 1;
                    fijo.texto = format!("vuelta {n}");
                    reemplazar(&d, &fijo).unwrap();
                }
            })
        };
        for n in 0..60 {
            let mut m = Mensaje::nota("nuevo", &sello(2, 2));
            m.id = format!("n{n}");
            anadir(&d, &m).unwrap();
        }
        hecho.store(true, std::sync::atomic::Ordering::Relaxed);
        editor.join().unwrap();
        let leido = Cuaderno::leer(&std::fs::read_to_string(d.join("guardados.jsonl")).unwrap());
        assert_eq!(leido.mensajes.len(), 61, "se perdieron mensajes");
        assert_eq!(leido.lineas_rotas, 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn reemplazar_cambia_solo_su_linea_y_conserva_lo_que_no_se_entiende() {
        let d = carpeta_temporal("reemplazar");
        let mut uno = Mensaje::nota("primero", &sello(1, 1));
        uno.id = "m1".into();
        let mut dos = Mensaje::nota("segundo", &sello(2, 2));
        dos.id = "m2".into();
        anadir(&d, &uno).unwrap();
        // Una linea de una version mas nueva, que aqui no se entiende.
        std::fs::OpenOptions::new()
            .append(true)
            .open(d.join("guardados.jsonl"))
            .map(|mut f| std::io::Write::write_all(&mut f, b"{lo que venga del futuro}\n"))
            .unwrap()
            .unwrap();
        anadir(&d, &dos).unwrap();

        dos.texto = "segundo, corregido".into();
        assert!(reemplazar(&d, &dos).unwrap());

        let c = Cuaderno::leer_de(&d).unwrap();
        assert_eq!(c.mensajes.len(), 2);
        assert_eq!(c.mensajes[0].texto, "primero", "el otro no se toca");
        assert_eq!(c.mensajes[1].texto, "segundo, corregido");
        assert_eq!(c.lineas_rotas, 1, "la linea rara sigue ahi");

        // Caso negativo: un mensaje que no esta no escribe nada.
        let mut ajeno = Mensaje::nota("de otro sitio", &sello(3, 3));
        ajeno.id = "m9".into();
        assert!(!reemplazar(&d, &ajeno).unwrap());
        assert_eq!(Cuaderno::leer_de(&d).unwrap().mensajes.len(), 2);
    }

    /// Lo que escribia `reescribir_con_el` antes de Android 0.261 (todo en
    /// una cadena), para comparar los bytes.
    fn reescrito_de_antes(texto: &str, m: &Mensaje) -> Option<String> {
        let nueva = serde_json::to_string(m).unwrap();
        let mut salida = String::new();
        let mut encontrado = false;
        for linea in texto.lines() {
            if puede_ser_suya(linea, &m.id)
                && serde_json::from_str::<Mensaje>(linea).is_ok_and(|otro| otro.id == m.id)
            {
                salida.push_str(&nueva);
                encontrado = true;
            } else {
                salida.push_str(linea);
            }
            salida.push('\n');
        }
        encontrado.then_some(salida)
    }

    #[test]
    fn reemplazar_por_bufer_escribe_los_mismos_bytes_que_antes() {
        let d = carpeta_temporal("reemplazar-bufer");
        for i in 0..40 {
            let mut m = Mensaje::nota(&format!("nota {i} con \"comillas\" y ñ"), &sello(i, i));
            // Ids repetidos: se cambian todas sus lineas, como antes.
            m.id = format!("m{}", i % 17);
            anadir(&d, &m).unwrap();
        }
        std::fs::OpenOptions::new()
            .append(true)
            .open(d.join("guardados.jsonl"))
            .map(|mut f| std::io::Write::write_all(&mut f, b"{roto\r\n\n   \nm3 sin cerrar"))
            .unwrap()
            .unwrap();
        for id in ["m3", "m16", "m0", "nadie"] {
            let fichero = d.join("guardados.jsonl");
            let antes = std::fs::read_to_string(&fichero).unwrap();
            let mut m = Mensaje::nota("cambiado", &sello(99, 99));
            m.id = id.into();
            let esperado = reescrito_de_antes(&antes, &m);
            assert_eq!(reemplazar(&d, &m).unwrap(), esperado.is_some(), "{id}");
            let ahora = std::fs::read_to_string(&fichero).unwrap();
            assert_eq!(ahora, esperado.unwrap_or(antes), "{id}");
        }
    }

    #[test]
    fn quitar_saca_solo_los_pedidos_y_conserva_lo_que_no_se_entiende() {
        let d = carpeta_temporal("quitar");
        let mut uno = Mensaje::nota("primero", &sello(1, 1));
        uno.id = "m1".into();
        let mut dos = Mensaje::nota("segundo", &sello(2, 2));
        dos.id = "m2".into();
        anadir(&d, &uno).unwrap();
        std::fs::OpenOptions::new()
            .append(true)
            .open(d.join("guardados.jsonl"))
            .map(|mut f| std::io::Write::write_all(&mut f, b"{lo que venga del futuro}\n"))
            .unwrap()
            .unwrap();
        anadir(&d, &dos).unwrap();

        let ids = std::collections::BTreeSet::from(["m2".to_string()]);
        let idos = quitar(&d, &ids).unwrap();
        assert_eq!(idos.len(), 1);
        assert_eq!(idos[0].texto, "segundo", "devuelve el quitado entero");
        let c = Cuaderno::leer_de(&d).unwrap();
        assert_eq!(c.mensajes.len(), 1);
        assert_eq!(c.mensajes[0].id, "m1");
        assert_eq!(c.lineas_rotas, 1, "la linea rara sigue ahi");
        // Caso negativo: lo que ya no esta no quita ni reescribe nada.
        assert!(quitar(&d, &ids).unwrap().is_empty());
        assert_eq!(Cuaderno::leer_de(&d).unwrap().mensajes.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cambiar_lee_toca_y_guarda_de_una_vez_y_solo_si_cambio() {
        let d = carpeta_temporal("cambiar");
        let mut lista = Mensaje::nota("# L\n\n- [ ] pan", &sello(1, 1));
        lista.id = "l1".into();
        anadir(&d, &lista).unwrap();
        let hecho = cambiar(&d, "l1", |m| {
            m.texto.push_str("\n- [ ] sal");
            true
        })
        .unwrap()
        .unwrap();
        assert_eq!(hecho.texto, "# L\n\n- [ ] pan\n- [ ] sal");
        assert_eq!(
            Cuaderno::leer_de(&d).unwrap().mensajes[0].texto,
            hecho.texto
        );
        // Sin cambio no se reescribe: el fichero sigue siendo el mismo.
        let antes = std::fs::read_to_string(d.join("guardados.jsonl")).unwrap();
        let igual = cambiar(&d, "l1", |_| false).unwrap().unwrap();
        assert_eq!(igual.texto, hecho.texto);
        assert_eq!(
            std::fs::read_to_string(d.join("guardados.jsonl")).unwrap(),
            antes
        );
        // Caso negativo: uno que ya no esta no se inventa ni escribe nada.
        assert!(cambiar(&d, "borrado", |_| true).unwrap().is_none());
        assert_eq!(
            std::fs::read_to_string(d.join("guardados.jsonl")).unwrap(),
            antes
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn solo_se_lee_la_linea_que_lleva_el_id() {
        assert!(puede_ser_suya(r#"{"id":"m-12","texto":"a"}"#, "m-12"));
        assert!(!puede_ser_suya(r#"{"id":"m-13","texto":"a"}"#, "m-12"));
        // Con un escape en la linea o en el id, por si acaso se lee.
        assert!(puede_ser_suya(r#"{"id":"m-12"}"#, "m-12"));
        assert!(puede_ser_suya(r#"{"id":"a\/b"}"#, "a/b"));
        assert!(puede_ser_suya(r#"{"id":"cañ"}"#, "cañ"));
        assert!(puede_ser_suya("{}", ""));
    }

    #[test]
    fn cambiar_entre_muchos_da_con_el_suyo_y_deja_los_demas() {
        let d = carpeta_temporal("cambiar-muchos");
        for n in 0..50 {
            let mut m = Mensaje::nota(&format!("texto {n}"), &sello(n, n));
            m.id = format!("m{n}");
            // Uno contesta a otro: su linea lleva el id de aquel sin serlo.
            if n == 31 {
                m.responde_a = Some("m3".into());
            }
            anadir(&d, &m).unwrap();
        }
        let hecho = cambiar(&d, "m3", |m| {
            m.texto = "nuevo".into();
            true
        })
        .unwrap()
        .unwrap();
        assert_eq!(hecho.id, "m3");
        let leido = Cuaderno::leer_de(&d).unwrap().mensajes;
        assert_eq!(leido.len(), 50);
        for m in &leido {
            let esperado = if m.id == "m3" {
                "nuevo".to_string()
            } else {
                format!("texto {}", &m.id[1..])
            };
            assert_eq!(m.texto, esperado, "{}", m.id);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    fn sello(cuando: i64, numero: i64) -> Sello {
        Sello {
            cuando,
            numero,
            aparato: "K7Q2".into(),
            proyecto: "pr-1".into(),
        }
    }

    #[test]
    fn un_mensaje_con_sus_tres_codigos_se_reconoce_y_no_pierde_campos() {
        let original = r#"{"id":"1757939357123","cuando":1757939357123,"texto":"hola","numero":47,"uid":"RVK5YHKCX7","aparato":"K7Q2","recibidoDe":"Max phone · K7Q2","vieneDe":{"x":1}}"#;
        let m: Mensaje = serde_json::from_str(original).unwrap();
        assert_eq!(m.codigo_chat().as_deref(), Some("47·K7Q2"));
        assert_eq!(m.codigo_unico(), "RVK5YHKCX7");
        let mut otro = m.clone();
        assert!(m.mismo_que(&otro));
        otro.cuando += 1;
        assert!(!m.mismo_que(&otro), "otra fecha: no es el mismo");
        let vuelta = serde_json::to_value(&m).unwrap();
        for campo in ["recibidoDe", "vieneDe", "numero", "uid", "aparato"] {
            assert!(vuelta.get(campo).is_some(), "se perdio {campo}");
        }
    }

    fn cuaderno_de_prueba() -> &'static str {
        concat!(
            r#"{"id":"m1","cuando":1725500000000,"clase":"NOTA","texto":"comprar cemento"}"#,
            "\n",
            r#"{"id":"m2","cuando":1725500001000,"clase":"VOZ","nombre":"voz-1.m4a","duracionMs":4200,"transcripcion":"llamar al aparejador"}"#,
            "\n",
            r#"{"id":"m3","cuando":1725500002000,"clase":"IMAGEN","nombre":"fachada.jpg","bytes":204800,"proyecto":"pr-1","emoji":"P","fijado":true}"#,
            "\n",
            r#"{"id":"m4","cuando":1725500003000,"clase":"COSA_NUEVA","texto":"de una version futura"}"#,
            "\n"
        )
    }

    #[test]
    fn se_leen_los_mensajes_con_sus_campos() {
        let c = Cuaderno::leer(cuaderno_de_prueba());
        assert_eq!(c.mensajes.len(), 4);
        assert_eq!(c.lineas_rotas, 0);
        assert_eq!(c.mensajes[0].clase, Some(Clase::Nota));
        assert_eq!(c.mensajes[0].texto, "comprar cemento");
        assert_eq!(c.mensajes[2].emoji.as_deref(), Some("P"));
        assert!(c.mensajes[2].fijado);
        assert_eq!(c.mensajes[2].bytes, 204_800);
    }

    #[test]
    fn una_linea_rota_no_se_lleva_el_cuaderno() {
        // Es la razon de ser del formato: si un corte de luz a mitad de
        // escribir tumbara la lectura entera, el usuario perderia todo el
        // cuaderno en vez de un mensaje.
        let texto = concat!(
            r#"{"id":"a","cuando":1,"clase":"NOTA","texto":"antes"}"#,
            "\n",
            r#"{"id":"b","cuando":2,"clase":"NOT"#,
            "\n",
            r#"{"id":"c","cuando":3,"clase":"NOTA","texto":"despues"}"#,
            "\n"
        );
        let c = Cuaderno::leer(texto);
        assert_eq!(c.mensajes.len(), 2, "se perdieron los buenos");
        assert_eq!(c.lineas_rotas, 1);
        assert_eq!(c.mensajes[1].texto, "despues");
    }

    #[test]
    fn las_lineas_rotas_se_cuentan_y_no_se_callan() {
        // Si un cuaderno de mil ensena novecientos, el usuario tiene que
        // enterarse de que faltan cien y no creer que nunca existieron.
        let c = Cuaderno::leer("{roto\n{tambien roto\n");
        assert!(c.mensajes.is_empty());
        assert_eq!(c.lineas_rotas, 2);
    }

    #[test]
    fn una_clase_que_no_conocemos_se_lee_igual() {
        // El movil anade clases con el tiempo. Rechazar la linea entera por
        // una palabra desconocida perderia su texto, que si se entiende.
        let c = Cuaderno::leer(cuaderno_de_prueba());
        assert_eq!(
            c.mensajes[3].clase,
            Some(Clase::Otra("COSA_NUEVA".into())),
            "una clase futura tiene que llegar con su nombre"
        );
        assert_eq!(c.mensajes[3].texto, "de una version futura");
    }

    #[test]
    fn de_una_nota_de_voz_se_ensena_lo_que_dijo() {
        // El texto de un mensaje de voz suele venir vacio, y ensenar
        // «voz-1.m4a» no le dice nada a nadie.
        let c = Cuaderno::leer(cuaderno_de_prueba());
        assert_eq!(c.mensajes[1].resumen(), "llamar al aparejador");
        // Y sin transcripcion, al menos el nombre.
        let sin = Cuaderno::leer(r#"{"id":"z","clase":"VOZ","nombre":"voz-9.m4a"}"#);
        assert_eq!(sin.mensajes[0].resumen(), "voz-9.m4a");
        // Un mensaje sin nada no inventa texto.
        let vacio = Cuaderno::leer(r#"{"id":"z"}"#);
        assert_eq!(vacio.mensajes[0].resumen(), "");
    }

    #[test]
    fn de_una_nota_con_fotos_no_se_ensena_la_ruta() {
        let m = Mensaje {
            texto: "hola\n![](pixpin:files/guardados/pc/c/notas/1-a.png)\n![planta|300](notas/2.png) fin".into(),
            ..Default::default()
        };
        assert_eq!(m.resumen(), "hola\n🖼\n🖼 planta fin");
        // Caso negativo: un `![` sin cerrar se queda como se escribio.
        assert_eq!(sin_rutas_de_fotos("mira ![esto"), "mira ![esto");
        // Una ruta de Windows con parentesis no deja un trozo detras.
        assert_eq!(
            sin_rutas_de_fotos(r"ver ![](C:\Fotos (2)\a.png) y ![b](<x (1.png>)."),
            "ver 🖼 y 🖼 b."
        );
    }

    #[test]
    fn cada_conversacion_tiene_lo_suyo() {
        let c = Cuaderno::leer(cuaderno_de_prueba());
        // La general son los que no llevan proyecto, y `None` no es lo mismo
        // que una cadena vacia: los mensajes de antes de que existieran los
        // proyectos siguen siendo de la general.
        assert_eq!(c.de_conversacion(None).len(), 3);
        assert_eq!(c.de_conversacion(Some("pr-1")).len(), 1);
        assert!(c.de_conversacion(Some("no-existe")).is_empty());
    }

    #[test]
    fn un_cuaderno_vacio_es_un_cuaderno() {
        // Caso negativo: cero mensajes no es un error, es un cuaderno recien
        // estrenado.
        let c = Cuaderno::leer("");
        assert!(c.mensajes.is_empty());
        assert_eq!(c.lineas_rotas, 0);
        // Y las lineas en blanco no cuentan como rotas.
        let d = Cuaderno::leer("\n\n   \n");
        assert_eq!(d.lineas_rotas, 0);
    }

    #[test]
    fn un_mensaje_al_que_le_faltan_campos_abre_igual() {
        // La misma regla que los ajustes: lo que falta toma su valor por
        // defecto en vez de tumbar la linea.
        let c = Cuaderno::leer(r#"{"id":"solo-id"}"#);
        assert_eq!(c.mensajes.len(), 1);
        assert_eq!(c.mensajes[0].id, "solo-id");
        assert_eq!(c.mensajes[0].cuando, 0);
        assert!(c.mensajes[0].clase.is_none());
        assert!(!c.mensajes[0].fijado);
    }

    fn carpeta(etiqueta: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("pixpin-cuaderno-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn escribir_una_nota_anade_una_linea_y_no_toca_las_de_antes() {
        let d = carpeta("anadir");
        let vieja = Mensaje::nota("lo de ayer", &sello(1_725_500_000_000, 1));
        anadir(&d, &vieja).unwrap();
        let antes = std::fs::read_to_string(d.join("guardados.jsonl")).unwrap();
        let nueva = Mensaje::nota("lo de hoy", &sello(1_725_600_000_000, 2));
        anadir(&d, &nueva).unwrap();
        let texto = std::fs::read_to_string(d.join("guardados.jsonl")).unwrap();
        assert!(texto.starts_with(&antes), "la linea de antes, intacta");
        assert_eq!(texto.lines().count(), 2);

        let c = Cuaderno::leer(&texto);
        assert_eq!(c.lineas_rotas, 0);
        assert_eq!(c.mensajes[1].texto, "lo de hoy");
        assert_eq!(c.mensajes[1].clase, Some(Clase::Nota));
        assert_eq!(c.mensajes[1].codigo_chat().as_deref(), Some("2·K7Q2"));
        assert_eq!(c.mensajes[1].codigo_unico().len(), crate::codigos::LARGO);
        // Dos notas seguidas no comparten codigo unico.
        assert_ne!(c.mensajes[0].codigo_unico(), c.mensajes[1].codigo_unico());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn el_numero_siguiente_es_el_mayor_mas_uno_y_va_por_conversacion() {
        let c = Cuaderno::leer(concat!(
            r#"{"id":"a","numero":7,"proyecto":"pr-1"}"#,
            "\n",
            r#"{"id":"b","numero":3,"proyecto":"pr-1"}"#,
            "\n",
            r#"{"id":"c","numero":41,"proyecto":"otro"}"#,
            "\n",
            r#"{"id":"d","numero":2}"#,
            "\n"
        ));
        assert_eq!(
            c.siguiente_numero(Some("pr-1")),
            8,
            "el mayor, no cuantos hay"
        );
        assert_eq!(c.siguiente_numero(Some("otro")), 42);
        assert_eq!(c.siguiente_numero(None), 3, "la general va aparte");
        // Una conversacion sin nada empieza por el uno.
        assert_eq!(c.siguiente_numero(Some("nueva")), 1);
    }

    #[test]
    fn una_linea_rota_al_final_no_se_lleva_las_buenas() {
        let d = carpeta("rota");
        anadir(&d, &Mensaje::nota("buena", &sello(1, 1))).unwrap();
        // Como si se hubiera cortado la luz a mitad de escribir la segunda.
        std::fs::write(
            d.join("guardados.jsonl"),
            format!(
                "{}{}",
                std::fs::read_to_string(d.join("guardados.jsonl")).unwrap(),
                r#"{"id":"a","cuando":"#
            ),
        )
        .unwrap();
        let c = Cuaderno::leer_de(&d).unwrap();
        assert_eq!(c.mensajes.len(), 1, "la buena se lee");
        assert_eq!(c.lineas_rotas, 1, "y la rota se cuenta, no se calla");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_clase_sale_de_la_extension_y_lo_raro_es_un_archivo() {
        assert_eq!(clase_de_nombre("fachada.JPG"), Clase::Imagen);
        assert_eq!(clase_de_nombre("plano.png"), Clase::Imagen);
        assert_eq!(clase_de_nombre("voz-1.m4a"), Clase::Voz);
        assert_eq!(clase_de_nombre("presupuesto.pdf"), Clase::Archivo);
        // Caso negativo: lo desconocido y lo que no tiene extension no se
        // fingen imagenes.
        assert_eq!(clase_de_nombre("cosa.xyz"), Clase::Archivo);
        assert_eq!(clase_de_nombre("LEEME"), Clase::Archivo);
    }

    #[test]
    fn un_adjunto_guarda_la_ruta_de_dentro_del_proyecto_no_la_del_escritorio() {
        let m = Mensaje::adjunto(
            Clase::Imagen,
            "fachada.jpg",
            "archivos/fachada.jpg",
            204_800,
            &sello(1_725_500_000_000, 4),
        );
        assert_eq!(m.ruta.as_deref(), Some("archivos/fachada.jpg"));
        assert!(!m.ruta.as_deref().unwrap().contains(':'), "nada absoluto");
        assert_eq!(m.nombre, "fachada.jpg");
        assert_eq!(m.bytes, 204_800);
        assert_eq!(m.codigo_chat().as_deref(), Some("4·K7Q2"));
        // Lo que se ensena de el es su nombre: no tiene texto.
        assert_eq!(m.resumen(), "fachada.jpg");
    }

    #[test]
    fn cada_seccion_se_queda_con_lo_suyo() {
        let c = Cuaderno::leer(concat!(
            r#"{"id":"n","clase":"NOTA","texto":"hola"}"#,
            "\n",
            r#"{"id":"i","clase":"IMAGEN","nombre":"a.jpg"}"#,
            "\n",
            r#"{"id":"a","clase":"ARCHIVO","nombre":"plano.pdf"}"#,
            "\n",
            r#"{"id":"v","clase":"VOZ","nombre":"v.m4a"}"#,
            "\n",
            r#"{"id":"d","clase":"DIBUJO","nombre":"croquis"}"#,
            "\n",
            r#"{"id":"p","clase":"PAGINA","nombre":"plano.pdf","fijado":true}"#,
            "\n",
            r#"{"id":"b","clase":"NOTA","texto":"caduca","enBuzon":true}"#,
            "\n"
        ));
        let ids =
            |s: Seccion| -> Vec<&str> { c.de_seccion(s).iter().map(|m| m.id.as_str()).collect() };
        // «Todo» es todo lo que no esta en el buzon: el buzon es un aparte,
        // no una etiqueta mas.
        assert_eq!(ids(Seccion::Todo), ["n", "i", "a", "v", "d", "p"]);
        assert_eq!(ids(Seccion::Fotos), ["i"]);
        // Una pagina de plano es un archivo para quien lo busca: lo que
        // importa es que se abre fuera, no de que clase es por dentro.
        assert_eq!(ids(Seccion::Archivos), ["a", "p"]);
        assert_eq!(ids(Seccion::Voz), ["v"]);
        assert_eq!(ids(Seccion::Dibujos), ["d"]);
        assert_eq!(ids(Seccion::Fijados), ["p"]);
        assert_eq!(ids(Seccion::Buzon), ["b"]);
    }

    #[test]
    fn el_primer_enlace_con_protocolo_y_sin_puntuacion() {
        assert_eq!(primer_enlace("nada"), None);
        assert_eq!(primer_enlace("//nada www."), None);
        assert_eq!(
            primer_enlace("mira (www.a.es/x). y https://b.es/c,").as_deref(),
            Some("https://b.es/c")
        );
        assert_eq!(
            primer_enlace("mira (www.a.es/x).").as_deref(),
            Some("https://www.a.es/x")
        );
    }

    #[test]
    fn los_videos_y_los_enlaces_tienen_su_seccion() {
        let c = Cuaderno::leer(concat!(
            r#"{"id":"f","clase":"IMAGEN","nombre":"a.jpg"}"#,
            "\n",
            r#"{"id":"v1","clase":"IMAGEN","nombre":"clip.MP4"}"#,
            "\n",
            r#"{"id":"v2","clase":"ARCHIVO","nombre":"obra.mov"}"#,
            "\n",
            r#"{"id":"a","clase":"ARCHIVO","nombre":"plano.pdf"}"#,
            "\n",
            r#"{"id":"e","clase":"NOTA","texto":"mira (https://ejemplo.com/x)"}"#,
            "\n",
            r#"{"id":"w","clase":"NOTA","texto":"en www.pixpin.app hoy"}"#,
            "\n",
            r#"{"id":"n","clase":"NOTA","texto":"sin enlace: http:// ni www."}"#,
            "\n"
        ));
        let ids =
            |s: Seccion| -> Vec<&str> { c.de_seccion(s).iter().map(|m| m.id.as_str()).collect() };
        assert_eq!(ids(Seccion::Videos), ["v1", "v2"]);
        // Caso negativo: un video no es una foto ni un archivo mas.
        assert_eq!(ids(Seccion::Fotos), ["f"]);
        assert_eq!(ids(Seccion::Archivos), ["a"]);
        assert_eq!(ids(Seccion::Enlaces), ["e", "w"]);
        assert!(Seccion::Videos.es_cuadricula());
        assert!(!Seccion::Enlaces.es_cuadricula());
    }

    #[test]
    fn una_mini_aplicacion_lleva_su_documento_dentro_del_mensaje() {
        let m = Mensaje::miniapp("tabla", "Mediciones", r#"{"nombre":"x"}"#, &sello(10, 1));
        assert_eq!(m.clase, Some(Clase::MiniApp));
        assert_eq!(m.miniapp.as_deref(), Some("tabla"));
        assert_eq!(m.texto, r#"{"nombre":"x"}"#);
        // El documento va en `texto`, NO en un fichero: un fichero que el
        // movil no sabe abrir seria un mensaje vacio alli.
        assert_eq!(m.ruta, None);
        assert_eq!(m.referencia, None);
        // Y sale en «archivos», que es donde Android pone las mini-apps.
        let c = Cuaderno {
            mensajes: vec![m],
            lineas_rotas: 0,
        };
        assert_eq!(c.de_seccion(Seccion::Archivos).len(), 1);
        assert!(c.de_seccion(Seccion::Fotos).is_empty());
    }

    #[test]
    fn la_galeria_ensena_el_proyecto_entero() {
        // El usuario lo corrigio: «quiero que se vea TODO lo que esta en el
        // proyecto en el celular Android». Nada se filtra; lo que cambia
        // respecto a `Todo` es que se mira en cuadricula.
        let c = Cuaderno::leer(concat!(
            r#"{"id":"d1","clase":"DIBUJO","nombre":"Tesis base"}"#,
            "\n",
            r#"{"id":"d2","clase":"DIBUJO","nombre":"↳ Zona de la página 1"}"#,
            "\n",
            r#"{"id":"p1","clase":"PAGINA","nombre":"GE_Sem16 · 5","pagina":5}"#,
            "\n",
            r#"{"id":"a1","clase":"ARCHIVO","nombre":"GE_Sem16.pdf"}"#,
            "\n",
            r#"{"id":"a2","clase":"ARCHIVO","nombre":"notas.docx"}"#,
            "\n",
            r#"{"id":"i1","clase":"IMAGEN","nombre":"foto.jpg"}"#,
            "\n",
            r#"{"id":"n1","clase":"NOTA","texto":"hola"}"#,
            "\n"
        ));
        let ids: Vec<&str> = c
            .de_seccion(Seccion::Galeria)
            .iter()
            .map(|m| m.id.as_str())
            .collect();
        // Lo que una hoja produce: lienzos, sub-lienzos y paginas de PDF.
        assert_eq!(ids, ["d1", "d2", "p1"]);
        // Caso negativo, y es lo que el usuario corrigio: un PDF suelto, un
        // .docx, una foto o una nota NO son hojas del proyecto, y la pantalla
        // de proyectos de Android tampoco los ensena.
        for fuera in ["a1", "a2", "i1", "n1"] {
            assert!(!ids.contains(&fuera), "no deberia estar {fuera}");
        }
        // Y va en cuadricula, que es lo que la hace una galeria.
        assert!(Seccion::Galeria.es_cuadricula());
        assert!(!Seccion::Todo.es_cuadricula());
    }

    #[test]
    fn la_galeria_es_la_primera_pestana_y_lo_del_buzon_no_se_cuela() {
        // Es la que se abre al pulsar el titulo del proyecto.
        assert_eq!(Seccion::TODAS[0], Seccion::Galeria);
        // Caso negativo: un lienzo en el buzon esta ahi para decidir si se
        // queda, y ensenarlo ya en la galeria seria darlo por aceptado.
        let c = Cuaderno::leer(r#"{"id":"d","clase":"DIBUJO","enBuzon":true}"#);
        assert!(c.de_seccion(Seccion::Galeria).is_empty());
        assert_eq!(c.de_seccion(Seccion::Buzon).len(), 1);
    }

    #[test]
    fn los_mensajes_de_sistema_no_salen_en_ninguna_seccion() {
        let c = Cuaderno::leer(concat!(
            r#"{"id":"auto-letra-romans.shx","clase":"ARCHIVO","nombre":"romans.shx","ruta":"pixpin:files/guardados/fuentes-shx/romans.shx"}"#,
            "\n",
            r#"{"id":"auto-figuras","clase":"ARCHIVO","nombre":"figuras.json","fijado":true}"#,
            "\n",
            r#"{"id":"n1","clase":"NOTA","texto":"auto-guardado de la obra"}"#,
            "\n",
            r#"{"id":"a1","clase":"ARCHIVO","nombre":"auto-plano.dwg"}"#,
            "\n"
        ));
        assert!(es_de_sistema(&c.mensajes[0]) && es_de_sistema(&c.mensajes[1]));
        // Caso negativo: por el id, nunca por lo que dice o como se llama.
        assert!(!es_de_sistema(&c.mensajes[2]) && !es_de_sistema(&c.mensajes[3]));
        let ids =
            |s: Seccion| -> Vec<&str> { c.de_seccion(s).iter().map(|m| m.id.as_str()).collect() };
        assert_eq!(ids(Seccion::Todo), ["n1", "a1"]);
        assert_eq!(ids(Seccion::Archivos), ["a1"]);
        assert!(ids(Seccion::Fijados).is_empty());
    }

    #[test]
    fn un_pdf_se_reconoce_por_su_nombre_con_mayusculas_o_sin_ellas() {
        let pdf = |nombre: &str| Mensaje {
            clase: Some(Clase::Archivo),
            nombre: nombre.into(),
            ..Default::default()
        };
        assert!(es_pdf(&pdf("informe.pdf")));
        assert!(es_pdf(&pdf("INFORME.PDF")));
        // Casos negativos: sin extension, con el punto dentro del nombre y
        // una clase que no es un archivo.
        assert!(!es_pdf(&pdf("pdf")));
        assert!(!es_pdf(&pdf("mi.pdf.zip")));
        assert!(!es_pdf(&Mensaje {
            clase: Some(Clase::Dibujo),
            nombre: "croquis.pdf".into(),
            ..Default::default()
        }));
    }

    #[test]
    fn los_indices_de_una_seccion_apuntan_a_sus_mismos_mensajes() {
        let c = Cuaderno::leer(concat!(
            r#"{"id":"n","clase":"NOTA","texto":"hola"}"#,
            "\n",
            r#"{"id":"i","clase":"IMAGEN","nombre":"a.jpg"}"#,
            "\n",
            r#"{"id":"d","clase":"DIBUJO","nombre":"croquis"}"#,
            "\n"
        ));
        // Son posiciones en la lista ENTERA, no en la seccion: en eso esta
        // toda la gracia, porque quien pinta guarda cosas en paralelo a esa
        // lista y las alcanza con este numero.
        assert_eq!(indices_de_seccion(&c.mensajes, Seccion::Dibujos), [2]);
        for s in Seccion::TODAS {
            let por_indice: Vec<&str> = indices_de_seccion(&c.mensajes, s)
                .into_iter()
                .map(|n| c.mensajes[n].id.as_str())
                .collect();
            let directos: Vec<&str> = c.de_seccion(s).iter().map(|m| m.id.as_str()).collect();
            assert_eq!(por_indice, directos, "{s:?}");
        }
        // Caso negativo: sin mensajes no hay indices que devolver, y no se
        // inventa el cero.
        assert!(indices_de_seccion(&[], Seccion::Todo).is_empty());
    }

    #[test]
    fn una_clase_que_no_conocemos_solo_sale_en_todo() {
        let c =
            Cuaderno::leer(r#"{"id":"x","clase":"COSA_NUEVA","texto":"de una version futura"}"#);
        assert_eq!(c.de_seccion(Seccion::Todo).len(), 1, "no se pierde");
        // Y no se cuela en ninguna de las demas fingiendo ser algo que no es.
        for s in [
            Seccion::Fotos,
            Seccion::Archivos,
            Seccion::Voz,
            Seccion::Dibujos,
            Seccion::Fijados,
            Seccion::Buzon,
        ] {
            assert!(c.de_seccion(s).is_empty(), "{s:?}");
        }
    }
}

#[cfg(test)]
mod pruebas_lineas {
    use super::*;

    #[test]
    fn las_lineas_hechas_fuera_quedan_igual_que_anadir_una_a_una() {
        let d = std::env::temp_dir().join(format!("pixpin-lineas-{}", std::process::id()));
        let (a, b) = (d.join("a"), d.join("b"));
        let m1 = Mensaje::nota(
            "uno",
            &Sello {
                cuando: 1,
                numero: 1,
                aparato: "K".into(),
                proyecto: "p".into(),
            },
        );
        let m2 = Mensaje::nota(
            "dos",
            &Sello {
                cuando: 2,
                numero: 2,
                aparato: "K".into(),
                proyecto: "p".into(),
            },
        );
        anadir(&a, &m1).unwrap();
        anadir(&a, &m2).unwrap();
        anadir_lineas(&b, &[linea_de(&m1).unwrap(), linea_de(&m2).unwrap()]).unwrap();
        let leer =
            |c: &std::path::Path| std::fs::read_to_string(c.join("guardados.jsonl")).unwrap();
        assert_eq!(leer(&a), leer(&b));
        // Caso negativo: ninguna linea no escribe nada raro.
        anadir_lineas(&b, &[]).unwrap();
        assert_eq!(leer(&a), leer(&b));
        let _ = std::fs::remove_dir_all(d);
    }
}

#[cfg(test)]
mod pruebas_versiones {
    use super::*;

    /// Una version tal como la escribe Android v0.145.0
    /// (`VersionesVinculadas.nueva`), con una clave que el PC no tiene.
    const DE_ANDROID: &str = r#"{"id":"nuevo","cuando":5000,"clase":"DIBUJO","texto":"planta","referencia":"dib-nuevo","proyecto":"p1","respondeA":"orig","numero":4,"uid":"NUEVOUID23","aparato":"MAXX","versionDe":"ORIGUID123","versionN":2,"escaneado":{"x":1}}"#;

    #[test]
    fn las_claves_de_la_version_se_leen_con_su_nombre_y_salen_igual() {
        let m: Mensaje = serde_json::from_str(DE_ANDROID).unwrap();
        assert_eq!(m.version_de.as_deref(), Some("ORIGUID123"));
        assert_eq!(m.version_n, Some(2));
        assert_eq!(m.responde_a.as_deref(), Some("orig"));
        // Ya no van en `resto`: no salen dos veces.
        assert!(!m.resto.contains_key("versionDe"));
        assert!(!m.resto.contains_key("versionN"));
        let vuelta: serde_json::Value = serde_json::to_value(&m).unwrap();
        assert_eq!(vuelta["versionDe"], "ORIGUID123");
        assert_eq!(vuelta["versionN"], 2);
        // Lo que el PC no entiende sigue tal cual.
        assert_eq!(vuelta["escaneado"]["x"], 1);
        let otra: Mensaje = serde_json::from_value(vuelta).unwrap();
        assert_eq!(otra.version_de, m.version_de);
        assert_eq!(otra.version_n, m.version_n);
    }

    #[test]
    fn un_mensaje_de_siempre_no_gana_ninguna_clave() {
        // Caso negativo: sin version, la linea es la de antes, sin
        // `"versionDe":null` que el movil tomaria por un cambio.
        let m = Mensaje::nota(
            "hola",
            &Sello {
                cuando: 1,
                numero: 1,
                aparato: "K7Q2".into(),
                proyecto: "p".into(),
            },
        );
        let linea = linea_de(&m).unwrap();
        assert!(!linea.contains("versionDe"), "{linea}");
        assert!(!linea.contains("versionN"), "{linea}");
        // Y una linea de antes (sin las claves) se lee sin version.
        let vieja: Mensaje = serde_json::from_str(r#"{"id":"a","cuando":1}"#).unwrap();
        assert_eq!((vieja.version_de, vieja.version_n), (None, None));
    }
}

#[cfg(test)]
mod pruebas_fuente {
    use super::*;

    #[test]
    fn la_foto_de_la_camara_se_vuelve_a_leer() {
        let mut m = Mensaje {
            id: "1".into(),
            ..Default::default()
        };
        crate::presencial::marcar_de_camara(&mut m.resto);
        let leido = Cuaderno::leer(&format!("{}\n", linea_de(&m).unwrap()));
        assert_eq!(leido.mensajes.len(), 1, "no se pierde");
        assert!(crate::presencial::es_de_camara(&leido.mensajes[0].resto));
        assert_eq!(leido.mensajes[0].origen, None);
    }

    #[test]
    fn la_linea_con_origen_repetido_se_rescata() {
        // Lo que escribia la reunion presencial con `origen` en `resto`.
        let linea = r#"{"id":"7","cuando":7,"clase":"IMAGEN","nombre":"foto.jpg","aparato":null,"origen":null,"origen":"camara","enGrabacion":{"de":"v","ms":5}}"#;
        let c = Cuaderno::leer(&format!("{linea}\n"));
        assert_eq!((c.mensajes.len(), c.lineas_rotas), (1, 0));
        let m = &c.mensajes[0];
        assert!(crate::presencial::es_de_camara(&m.resto));
        assert_eq!(m.origen, None, "el campo del mensaje queda vacio");
        assert!(m.resto.contains_key("enGrabacion"));
        // Caso negativo: un `origen` de verdad (un aparato) no se toca, y lo
        // que no es JSON sigue roto.
        let otra = r#"{"id":"8","origen":"K7Q2"}"#;
        assert_eq!(
            Cuaderno::leer(otra).mensajes[0].origen.as_deref(),
            Some("K7Q2")
        );
        assert_eq!(Cuaderno::leer("{no es json\n").lineas_rotas, 1);
    }
}

#[cfg(test)]
mod pruebas_leer_desde {
    use super::*;

    fn carpeta(etiqueta: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pixpin-leer-desde-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn nota(n: i64, texto: &str) -> Mensaje {
        Mensaje::nota(
            texto,
            &Sello {
                cuando: n,
                numero: n,
                aparato: "K".into(),
                proyecto: "p".into(),
            },
        )
    }

    fn textos(c: &Cuaderno) -> Vec<String> {
        c.mensajes.iter().map(|m| m.texto.clone()).collect()
    }

    /// Lo mismo que leerlo entero: lo de antes y lo anadido, juntos.
    fn juntar(antes: &mut Vec<String>, l: &Lectura) {
        match l {
            Lectura::Entera(c) => *antes = textos(c),
            Lectura::Anadida(c) => antes.extend(textos(c)),
            Lectura::Igual => {}
        }
    }

    #[test]
    fn solo_se_lee_lo_anadido_y_da_lo_mismo_que_leerlo_entero() {
        let d = carpeta("anadido");
        anadir(&d, &nota(1, "uno")).unwrap();
        anadir(&d, &nota(2, "dos")).unwrap();
        let (l, marca) = Cuaderno::leer_desde(&d, None).unwrap();
        assert!(matches!(l, Lectura::Entera(_)), "sin marca, entero");
        let mut visto = Vec::new();
        juntar(&mut visto, &l);
        assert_eq!(visto, ["uno", "dos"]);
        // Nada nuevo: igual.
        let (l, marca) = Cuaderno::leer_desde(&d, Some(&marca)).unwrap();
        assert!(matches!(l, Lectura::Igual));
        // Llegan dos: solo esas.
        anadir(&d, &nota(3, "tres")).unwrap();
        anadir(&d, &nota(4, "cuatro")).unwrap();
        let (l, marca) = Cuaderno::leer_desde(&d, Some(&marca)).unwrap();
        match &l {
            Lectura::Anadida(c) => assert_eq!(textos(c), ["tres", "cuatro"]),
            otra => panic!("tenia que ser lo anadido: {otra:?}"),
        }
        juntar(&mut visto, &l);
        assert_eq!(visto, textos(&Cuaderno::leer_de(&d).unwrap()));
        // Y otra vez, desde la marca nueva.
        anadir(&d, &nota(5, "cinco")).unwrap();
        let (l, _) = Cuaderno::leer_desde(&d, Some(&marca)).unwrap();
        assert!(matches!(l, Lectura::Anadida(_)));
        juntar(&mut visto, &l);
        assert_eq!(visto, textos(&Cuaderno::leer_de(&d).unwrap()));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn si_encoge_o_se_reescribe_lo_de_antes_se_lee_entero() {
        let d = carpeta("reescrito");
        for n in 1..=3 {
            anadir(&d, &nota(n, &format!("nota {n}"))).unwrap();
        }
        let (_, marca) = Cuaderno::leer_desde(&d, None).unwrap();
        // Se reescribe una de antes (mas larga) y se anade otra.
        let mut dos = Cuaderno::leer_de(&d).unwrap().mensajes[1].clone();
        dos.texto = "nota 2, cambiada y mas larga".into();
        assert!(reemplazar(&d, &dos).unwrap());
        anadir(&d, &nota(4, "nota 4")).unwrap();
        let (l, marca) = Cuaderno::leer_desde(&d, Some(&marca)).unwrap();
        match &l {
            Lectura::Entera(c) => {
                assert_eq!(c.mensajes[1].texto, "nota 2, cambiada y mas larga")
            }
            otra => panic!("lo de antes cambio: {otra:?}"),
        }
        // Se quita una: encoge.
        let fuera: std::collections::BTreeSet<String> =
            [Cuaderno::leer_de(&d).unwrap().mensajes[0].id.clone()].into();
        quitar(&d, &fuera).unwrap();
        let (l, _) = Cuaderno::leer_desde(&d, Some(&marca)).unwrap();
        match &l {
            Lectura::Entera(c) => assert_eq!(c.mensajes.len(), 3),
            otra => panic!("encogio: {otra:?}"),
        }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn una_linea_a_medias_no_cuenta_hasta_que_se_acaba() {
        use std::io::Write;
        let d = carpeta("a-medias");
        anadir(&d, &nota(1, "uno")).unwrap();
        let (_, marca) = Cuaderno::leer_desde(&d, None).unwrap();
        let linea = linea_de(&nota(2, "dos")).unwrap();
        let (mitad, resto) = linea.split_at(linea.len() / 2);
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(d.join("guardados.jsonl"))
            .unwrap();
        f.write_all(mitad.as_bytes()).unwrap();
        let (l, marca) = Cuaderno::leer_desde(&d, Some(&marca)).unwrap();
        match &l {
            Lectura::Anadida(c) => {
                assert!(c.mensajes.is_empty() && c.lineas_rotas == 0, "{c:?}")
            }
            otra => panic!("{otra:?}"),
        }
        // Al acabarse la linea sale (una vez, sin repetir lo de antes).
        writeln!(f, "{resto}").unwrap();
        let (l, _) = Cuaderno::leer_desde(&d, Some(&marca)).unwrap();
        let mut visto = vec!["uno".to_string()];
        juntar(&mut visto, &l);
        assert_eq!(visto, ["uno", "dos"]);
        // Caso negativo: sin fichero, el error de siempre.
        assert!(Cuaderno::leer_desde(&d.join("no-existe"), None).is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn una_linea_vieja_cambiada_del_mismo_largo_se_ve_aunque_lleguen_mas() {
        let d = carpeta("mismo-largo");
        // Lo bastante para que la linea cambiada quede lejos del final.
        let lineas: Vec<String> = (1..=2000)
            .map(|n| linea_de(&nota(n, &format!("[ ] tarea numero {n:04}"))).unwrap())
            .collect();
        anadir_lineas(&d, &lineas).unwrap();
        let (_, marca) = Cuaderno::leer_desde(&d, None).unwrap();
        // Se marca una casilla de en medio (el mismo largo) y llega otra.
        let texto = std::fs::read_to_string(d.join("guardados.jsonl")).unwrap();
        let cambiado = texto.replacen("[ ] tarea numero 1000", "[x] tarea numero 1000", 1);
        assert_eq!(cambiado.len(), texto.len());
        std::fs::write(d.join("guardados.jsonl"), cambiado).unwrap();
        anadir(&d, &nota(2001, "nueva")).unwrap();
        let (l, _) = Cuaderno::leer_desde(&d, Some(&marca)).unwrap();
        match &l {
            Lectura::Entera(c) => {
                assert_eq!(c.mensajes[999].texto, "[x] tarea numero 1000");
                assert_eq!(c.mensajes.len(), 2001);
            }
            otra => panic!("lo de antes cambio: {otra:?}"),
        }
        let _ = std::fs::remove_dir_all(d);
    }
}

/// **Lo que tarda en leerse un chat largo** (10-dic-2026, antes de tocar
/// nada; Android ee3f274b midio lo suyo igual): `cargo test -p
/// pindesk-proyecto --release medir_lectura -- --ignored --nocapture`.
#[cfg(test)]
mod medir_lectura {
    use super::*;
    use std::time::Instant;

    /// Un chat inventado de `n` mensajes como los de verdad: notas de largo
    /// variado, fotos del movil con sus campos y alguna tabla.
    pub(super) fn chat_inventado(n: usize) -> String {
        let mut s = String::new();
        for i in 0..n {
            let sello = Sello {
                cuando: 1_760_000_000_000 + i as i64 * 60_000,
                numero: i as i64 + 1,
                aparato: "K7Q2".into(),
                proyecto: "obra".into(),
            };
            let m = match i % 10 {
                0..=5 => Mensaje::nota(
                    &"Revisar el encofrado del forjado de la planta 2 antes del hormigonado. "
                        .repeat(1 + i % 4),
                    &sello,
                ),
                6..=8 => Mensaje::adjunto(
                    Clase::Imagen,
                    &format!("IMG_{i}.jpg"),
                    &format!("pixpin:files/guardados/{}_IMG_{i}.jpg", sello.cuando),
                    2_345_678,
                    &sello,
                ),
                _ => Mensaje::miniapp("tabla", "Pedido", &"a;b;c\n1;2;3\n".repeat(20), &sello),
            };
            s.push_str(&linea_de(&m).unwrap());
            s.push('\n');
        }
        s
    }

    #[test]
    #[ignore = "medicion: con --ignored --nocapture, mejor en --release"]
    fn medir_lectura() {
        let mejor_de = |f: &dyn Fn() -> Cuaderno, n: usize| {
            let mut mejor = f64::MAX;
            for _ in 0..3 {
                let t = Instant::now();
                assert_eq!(f().mensajes.len(), n);
                mejor = mejor.min(t.elapsed().as_secs_f64() * 1000.0);
            }
            mejor
        };
        for n in [2_000usize, 20_000, 60_000] {
            let texto = chat_inventado(n);
            let uno = mejor_de(&|| Cuaderno::leer_seguido(&texto), n);
            let cuatro = mejor_de(&|| Cuaderno::leer_en(&texto, 4), n);
            let t = Instant::now();
            let mut c = Cuaderno::leer_seguido(&texto).mensajes;
            c.sort_by_key(|m| m.cuando);
            let repetidos = crate::repetidos::sin_repetidos(&mut c);
            let derivado = t.elapsed().as_secs_f64() * 1000.0 - uno;
            println!(
                "{n} mensajes, {:.1} MB: un hilo {uno:.1} ms, cuatro {cuatro:.1} ms; \
                 ordenar y quitar repetidos ({repetidos}) {derivado:.1} ms (nucleos: {})",
                texto.len() as f64 / 1e6,
                std::thread::available_parallelism().map_or(1, |n| n.get())
            );
        }
    }

    /// Repartido da lo mismo que de una vez: la misma lista en el mismo
    /// orden y las mismas lineas rotas (Android `DatosIgualesTest`).
    #[test]
    fn repartido_da_lo_mismo_que_de_una_vez() {
        let mut texto = chat_inventado(3_001);
        // Lineas rotas, vacias y una ultima sin su salto.
        // Siempre tras un salto, para no romper la linea de al lado.
        let tras_un_salto = |t: &str, k: usize| k + t[k..].find('\n').unwrap() + 1;
        let k = tras_un_salto(&texto, texto.len() / 3);
        texto.insert_str(k, "{roto\n\n");
        let k = tras_un_salto(&texto, texto.len() / 2);
        texto.insert_str(k, "no es json\n");
        texto.push_str(
            &linea_de(&Mensaje::nota(
                "sin salto",
                &Sello {
                    cuando: 1,
                    numero: 1,
                    aparato: "A".into(),
                    proyecto: "p".into(),
                },
            ))
            .unwrap(),
        );
        // Mensaje no compara: se compara como se guarda.
        let lineas = |c: &Cuaderno| -> Vec<String> {
            c.mensajes.iter().map(|m| linea_de(m).unwrap()).collect()
        };
        let uno = Cuaderno::leer_seguido(&texto);
        assert_eq!(uno.lineas_rotas, 2);
        assert_eq!(uno.mensajes.len(), 3_002);
        for hilos in [1, 2, 3, 7, 64] {
            let varios = Cuaderno::leer_en(&texto, hilos);
            assert_eq!(varios.lineas_rotas, uno.lineas_rotas, "{hilos}");
            assert_eq!(lineas(&varios), lineas(&uno), "{hilos}");
        }
        // Y lo que se usa de verdad, decida lo que decida este equipo.
        assert_eq!(lineas(&Cuaderno::leer(&texto)), lineas(&uno));
    }

    #[test]
    fn partir_no_corta_ninguna_linea() {
        let texto = "a\nbb\nccc\ndddd\n";
        for n in 1..8 {
            let t = partir_por_lineas(texto, n);
            assert_eq!(t.concat(), texto);
            assert!(t.iter().all(|x| x.ends_with('\n')), "{n}: {t:?}");
        }
        // Caso negativo: vacio, ningun trozo; sin salto final, entero.
        assert!(partir_por_lineas("", 4).is_empty());
        assert_eq!(partir_por_lineas("sin salto", 4), vec!["sin salto"]);
    }
}
