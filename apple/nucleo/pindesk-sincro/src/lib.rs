//! Sincronizar con PinDesk Android por la red local.
//!
//! Es un puerto del protocolo del movil, no un diseño nuevo: cada numero,
//! cada rotulo y cada orden estan copiados de `sincro/` de PinDesk Android
//! (repositorio `1xmanMAX/PIXPIN_PRO_ANDROID`, commit `05722d9`) para que los
//! dos aparatos se entiendan **byte a byte**. Si algo de aqui parece
//! mejorable, casi siempre la respuesta es que hay que cambiarlo tambien
//! alli, o no habra sincronizacion.
//!
//! Lo que ya esta:
//!
//! - `codigo`: del codigo que se teclea a la clave del grupo (PBKDF2) y a la
//!   etiqueta publica que se anuncia en la red.
//! - `canal`: el saludo, las dos claves de sesion y los tramos cifrados.
//! - `mensajes`: las peticiones y respuestas del dialogo, en JSON.
//! - `canonico`: el JSON canonico y el resumen SHA-256 con que los dos
//!   aparatos saben si algo cambio (sobre un arbol propio que conserva los
//!   numeros tal cual, que `serde_json::Value` no lo hace).
//! - `diferencia`: el plan (traer, mandar, fusionar) a partir de dos
//!   inventarios y lo acordado.
//! - `fusion`: la fusion a tres bandas de lienzos, tablas, croquis y notas,
//!   y los parches con que viajan solo los cambios.
//! - `mezcla`: juntar dos versiones de un proyecto, hoja por hoja.
//! - `grupo`: el codigo del grupo, sus miembros, el codigo fijo de un
//!   aparato y la sena `47a`.
//!
//! - `base`: lo acordado con otro aparato, con el sello exacto del movil.
//! - `kotlin`: los `Mensaje` y `Proyecto` de Android como los escribe
//!   kotlinx, y el resumen de un mensaje.
//! - `disco`: lo que la sincronizacion lee y escribe de un aparato (un
//!   trait: cada aparato pone como guarda sus chats) y lo que es igual en
//!   todos; `copias`, la copia de antes de tocar nada.
//! - `al_lienzo`: una foto suelta al lienzo abierto del movil (`suelto`).
//! - `baliza`: descubrir rapido por UDP y que va primero mientras se graba.
//! - `emparejar`: unirse con el codigo sin teclear direcciones (la pregunta
//!   por la baliza) y el enlace `pindesk://emparejar` del QR.
//! - `camara`: el movil como camara de la reunion que graba el PC
//!   (`camara_remota` y las fotos y clips con `destino: "grabacion"`).
//! - `galeria`: la galeria de capturas que viaja, con sus fechas de irse.
//! - `figuras`: las figuras propias de «Mias», con altas y bajas.
//! - `compartidos`, `valla` e `invitacion`: los chats compartidos con otras
//!   personas (Android v0.122.0): llaves P-256, listas firmadas, la valla de
//!   archivos, la invitacion `PXI1` y la vuelta entre personas `PXC1`.
//! - `urgencias`: la revision de urgencia de una lista de tareas, que viaja
//!   con su mensaje y se junta tarea a tarea (Android v0.161.0).
//! - `quitar_aparatos`: quitar del grupo los aparatos que ya no se usan
//!   (Android dic-2026): las bajas que viajan en el saludo y su regla.
//! - `protocolo`: el `Respondedor` y la `Sesion`, peticion a peticion;
//!   `vuelta`, una vuelta entera como la lleva la pantalla del movil.
//!
//! El descubrimiento por mDNS vive en `pindesk-shell`, y el `Disco` del PC
//! (la vista Android sobre su almacen) en `pindesk-proyecto::vista`.

#![forbid(unsafe_code)]

pub mod a_mitad;
pub mod ademanda;
pub mod al_lienzo;
pub mod anotado;
pub mod archivados;
pub mod baliza;
pub mod base;
pub mod bases1;
pub mod borrados;
pub mod camara;
pub mod canal;
pub mod canonico;
pub mod captura_a_la_clase;
pub mod codigo;
pub mod compartidos;
pub mod copias;
pub mod diario;
pub mod diferencia;
pub mod diferencias;
pub mod disco;
#[cfg(any(test, feature = "simulador"))]
pub mod disco_android;
pub mod emparejar;
pub mod enlazados;
pub mod envio;
pub mod figuras;
pub mod formato_lienzo;
pub mod fusion;
pub mod galeria;
pub mod grupo;
pub mod hex;
pub mod invitacion;
pub mod kotlin;
pub mod lectura_por_delante;
pub mod lista_de_elegir;
pub mod medidas;
pub mod mensajes;
pub mod mezcla;
pub mod nube;
pub mod paradero;
pub mod prioridad;
pub mod protocolo;
pub mod puerta_del_marcador;
pub mod quitar_aparatos;
pub mod registros;
pub mod reintentos;
pub mod resumenes;
pub mod tras_corte;
pub mod trozos;
pub mod turno;
pub mod urgencias;
pub mod valla;
pub mod variantes;
pub mod vuelta;

/// La version del protocolo que se habla. Viaja en el saludo `hola`.
///
/// **La comprobacion es estricta y sin margen**: Android corta si el numero
/// no es exactamente el suyo. No hay negociacion ni rango, asi que una v3 y
/// una v4 no se hablan, y este numero hay que subirlo a la vez que alli.
///
/// Historia: la 2 mandaba el resumen detras de cada archivo; la 3 trajo los
/// codigos unicos, la fusion sin preguntar y los parches; la 4 (16-sep-2026)
/// hace viajar el borrado de un proyecto con las lapidas de chat.
pub const VERSION: u32 = 4;

/// **Lo que sabe hacer este aparato ademas del protocolo [VERSION]**
/// (27-oct-2026, Android `Protocolo.CAPACIDADES`). Va en el saludo
/// (`Hola::capacidades`) y solo se usa si **los dos** lo dicen: un PinDesk de
/// antes no manda ninguna, y con el todo va exactamente como antes. Ver
/// `diario` y `docs/manual-sincronizar-lo-nuevo.md`.
///
/// - [DIARIO], «`novedades`» (que chats siguen como quedaron, por el diario)
///   y `entero` en `base` (los dos quedaron identicos: apunta el cursor).
/// - [REANUDAR], un archivo grande cortado a medias sigue donde se quedo
///   (`desdeByte`, y `pon` con `reanudar`, que contesta antes de los trozos).
pub const DIARIO: &str = "diario1";
pub const REANUDAR: &str = "reanudar1";
/// - [formato_lienzo::CAPACIDAD] (`lienzopindesk1`, Android 0.243): abre y
///   reconoce lienzos `.pindesk` ademas de `.excalidraw`. Solo informa.
/// - [BORRADOS] (`borrados2`, Android 0.245): las marcas de borrado llevan
///   su testigo y quien borro, lo que sobrevive a un borrado se avisa y las
///   lapidas de proyecto se cumplen solas si no se toco (`borrados`).
/// - [COMPRIMIDO] (`comprimido1`, Android dic-2026): los JSON del protocolo
///   y los archivos de texto viajan con Deflate 1 (`canal::COMPRIMIDO_BIT`).
///   Recibir comprimido se sabe siempre; mandarlo, solo a quien lo dijo.
/// - [TROZOS] (`trozos1`, Android 0.282): los archivos binarios viajan por
///   trozos con un SHA-256 por trozo, se reanudan desde el ultimo trozo
///   confirmado, la cola pequena adelanta a la grande y la previa va antes
///   que el original (`trozos`, `protocolo::por_trozos`).
/// - [ademanda::CAPACIDAD] (`ademanda1`, Android 13-dic-2026): el PC dice en
///   el saludo que baja todo solo y contesta `ademanda_copias` y
///   `ademanda_ofrezco` (`ademanda`).
/// - [puerta_del_marcador::CAPACIDAD] (`marcas1`, Android 0.287.0): lee y
///   escribe las tareas con su marcador `🔗xxxx` sin ensenarlo
///   (`pindesk_frase::marcador`, `mini::Tarea::marca`). No cambia el
///   protocolo: cada aparato apunta lo que dice el otro
///   (`Disco::apuntar_capacidades`) y Android solo escribe un marcador si
///   todos los que reciben la lista lo saben.
/// - [diferencias::CAPACIDAD] (`desde1`, Android 0.288.0): el inventario por
///   diferencias desde el cursor (`diferencias`).
pub const CAPACIDADES: [&str; 9] = [
    DIARIO,
    REANUDAR,
    formato_lienzo::CAPACIDAD,
    BORRADOS,
    COMPRIMIDO,
    TROZOS,
    ademanda::CAPACIDAD,
    puerta_del_marcador::CAPACIDAD,
    diferencias::CAPACIDAD,
];
/// Ver [CAPACIDADES] y `trozos`.
pub const TROZOS: &str = trozos::CAPACIDAD;
/// Ver [CAPACIDADES] y `canal::Canal::mandar_comprimible`.
pub const COMPRIMIDO: &str = "comprimido1";
/// Ver `borrados::CAPACIDAD`.
pub const BORRADOS: &str = borrados::CAPACIDAD;
/// [CAPACIDADES] mas [camara::CAPACIDAD] (`camara1`): lo que dice el PC que
/// recibe las fotos y clips del movil en sus grabaciones. Va aparte porque
/// solo lo puede decir quien de verdad las atiende
/// ([`al_lienzo::Recibe::camara`]).
pub const CAPACIDADES_CON_CAMARA: [&str; 10] = [
    DIARIO,
    REANUDAR,
    formato_lienzo::CAPACIDAD,
    BORRADOS,
    COMPRIMIDO,
    TROZOS,
    ademanda::CAPACIDAD,
    puerta_del_marcador::CAPACIDAD,
    diferencias::CAPACIDAD,
    camara::CAPACIDAD,
];
/// **Lo que dice el iPad/iPhone en su `hola`** (1-nov-2026): que sabe
/// hacer de camara de la grabacion del PC (`camara_remota`, el aviso del PC
/// y los `suelto` con `destino: "grabacion"`).
pub const CAPACIDADES_DEL_IPAD: [&str; 1] = [camara::CAPACIDAD];
/// Desde aqui, un archivo se reanuda en vez de volver a mandarse entero.
pub const REANUDAR_DESDE: i64 = 1 << 20;

/// El tipo de servicio que se anuncia y se busca por mDNS al sincronizar.
///
/// Hasta nov-2026 era `_pixpin._tcp.` (y `_pixpinenvio`, `_pixpinrecibe`,
/// `_pixpinchat`): mientras haya aparatos sin actualizar, el PC anuncia y
/// busca con los dos (`pindesk_shell::mdns::tipo_de_antes`,
/// docs/formato-pindesk.md).
pub const SERVICIO: &str = "_pindesk._tcp.";
/// Mandar algo puntual a otro aparato: el que envia escucha y anuncia esto.
pub const SERVICIO_ENVIO: &str = "_pindeskenvio._tcp.";
/// Y al reves: el que RECIBE escucha y ensena su codigo, para que el otro se
/// lo mande. Es el caso de «pasarle esto al ordenador»: el PC ensena su QR y
/// el movil lo escanea.
pub const SERVICIO_RECIBIR: &str = "_pindeskrecibe._tcp.";
/// El puerto que se intenta primero. Si esta ocupado, Android cae a uno
/// efimero y lo dice en el saludo, asi que no se puede dar por fijo.
pub const PUERTO: u16 = 47474;
/// Los cuatro bytes de la sonda que manda quien solo quiere saber si hay
/// alguien escuchando, antes de hablar el protocolo.
pub const SONDA: &[u8; 4] = b"PING";
/// Lo que contesta quien esta vivo.
pub const SONDA_RESPUESTA: &[u8; 4] = b"PONG";
/// Cuantos mensajes se piden de una vez.
pub const MENSAJES_POR_TANDA: usize = 200;
/// Cuantos aparatos caben en un grupo: una letra cada uno, de la A a la Z.
pub const APARATOS_POR_GRUPO: usize = 26;

#[cfg(test)]
mod de_verdad;

#[cfg(test)]
mod compartidos_de_verdad;

#[cfg(test)]
mod diario_de_verdad;

#[cfg(test)]
mod baliza_de_verdad;
