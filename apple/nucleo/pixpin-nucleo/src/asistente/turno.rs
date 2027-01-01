//! **Un turno del asistente con los ajustes de `[asistente]`**, como el de
//! Windows (`apps/pixpin/src/asistente/{turno,nube,motor,acciones}.rs`).
//!
//! - **Quien contesta** ([`ia_que_motor`]): siempre la nube, como Windows
//!   desde el 27-oct-2026 (`f86732c`: fuera el modelo local, su descarga y
//!   sus ajustes `modelo`, `respaldo_local` y `mejor_vista`). `motor =
//!   "claude" | "deepseek"` es Claude Haiku 5.5 o DeepSeek V4.1 Flash (los
//!   modelos que fija `pindesk_ia::nube`) con la clave del Llavero; vacio o
//!   el `local` de antes, la nube que tenga clave, y sin ninguna, Claude
//!   ([`eleccion_con`]). La IA de Apple de sus servidores
//!   ([`crate::ia_apple`]) contesta con `motor = "apple"` o sin clave ni
//!   cuenta; la del aparato, en la que esto no cabe, la lleva Swift.
//! - **Pensar** (`pensar`): lo de los ajustes o, en automatico, solo las
//!   tareas complejas (`pindesk_ia::complejidad`), con la vuelta de planear,
//!   la hoja de trabajo de la conversacion y el reinicio del contexto al
//!   70 % (`buscar_historial` para lo viejo).
//! - **Las herramientas**: la nube recibe el catalogo entero (sin lo que el
//!   Mac aun no hace: hoja→lienzo, anotar documentos, las acciones de
//!   documentos y las del chat); para calcar una imagen, solo las que vienen
//!   a cuento (`seleccion`). Editar el lienzo y las figuras guardadas solo en una
//!   conversacion ([`super::en_la_conversacion`], E1), que tiene lienzo. El
//!   camino rapido (`pindesk_ia::rapido`) hace las ordenes simples sin
//!   modelo.
//! - **Lo que hace cada herramienta** ([`EjecutorDelMac`]): dibujar y
//!   calcar juntan los elementos del lienzo; las acciones de la app
//!   (tareas, notas, ventanas...) son pedidos del protocolo
//!   (`docs/protocolo-pedidos.md`) que hace Swift ([`AppIa::pedido`]), con
//!   las tareas resueltas por su nombre contra las listas de verdad
//!   (`pindesk_ia::tareas::hacer`) y la pregunta de «¿seguro?» en la burbuja
//!   ([`AppIa::confirmar`]); leer un PDF o una foto adjunta es Vision o
//!   PDFKit desde Swift ([`AppIa::leer_texto`]); `buscar_en_mis_cosas`
//!   busca en los documentos y chats del usuario ([`documentos`]), con
//!   permiso si contesta la nube (`documentos_a_la_nube`), y sus citas
//!   vuelven en [`RespuestaIa::citas`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use pindesk_ia::acciones::AccionApp;
use pindesk_ia::agente::{self, Ejecutor, Evento, Opciones};
use pindesk_ia::contexto::{self, Fuente};
use pindesk_ia::fechas::{self, Momento};
use pindesk_ia::herramientas::{Herramienta, Llamada};
use pindesk_ia::hoja_trabajo::{HojaDeTrabajo, ResumenDelTurno};
use pindesk_ia::motor::{Mensaje, Motor, Seguir};
use pindesk_ia::nube::{MotorNube, Proveedor, claves};
use pindesk_ia::pensar::Plan;
use pindesk_ia::tareas::{Chat, Fijas, FuenteTareas, VistaLista, VistaTarea};
use serde_json::Value;

use super::documentos::{self, LectorDelMac};
use super::{CitaIa, CorteIa, HerramientaUsada, MensajeIa, OyenteIa, RespuestaIa, Tanda};
use crate::{ErrorNucleo, Nucleo};

/// La ventana que se mide con Claude o DeepSeek (la de Windows,
/// `pensado::VENTANA_NUBE`): les cabe mucho mas, pero cada token se paga
/// en cada vuelta.
pub const VENTANA_NUBE: u32 = 64_000;

/// Cuantos mensajes de antes se mandan, y cuanto de cada uno (Windows).
const ULTIMOS: usize = 12;
const LARGO: usize = 1500;
/// Con la nube, todo lo de despues de la ultima «Conversación nueva»
/// (Windows, 22-oct-2026: «que cada conversacion no se limite a 2 o 3
/// mensajes sino que todo lo de esa conversacion»), de hasta 4000 letras
/// cada uno: lo unico que corta es la ventana (al 70 % se reinicia con la
/// hoja de trabajo, que resume lo de antes).
const ULTIMOS_NUBE: usize = usize::MAX;
const LARGO_NUBE: usize = 4000;

/// «(Ahora: vie 17-oct-2026 14:05, hora local del usuario.)» al final del
/// pedido, solo con la nube (Windows, 17-oct): con la hora de ahora y la de
/// cada archivo, el modelo entiende «lo de esta mañana» sin preguntar.
pub fn nota_de_ahora(ahora_utc_ms: i64, desfase_ms: i64) -> String {
    match pindesk_ia::fechas::fecha_y_hora(ahora_utc_ms, desfase_ms) {
        Some(f) => format!("\n\n(Ahora: {f}, hora local del usuario.)"),
        None => String::new(),
    }
}

/// Lo que se le devuelve al modelo de un texto leido (OCR, PDF).
const LEIDO_PARA_EL_MODELO: usize = 6000;

/// **Los ajustes `[asistente]`** que usa el turno (Swift los lee con
/// `Nucleo::ajustes`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AjustesIa {
    /// `claude` o `deepseek`; vacio o `local` (de cuando habia modelo
    /// local): la nube que tenga clave ([`eleccion_con`]).
    pub motor: String,
    /// `None`: automatico.
    pub pensar: Option<bool>,
    /// `""` preguntar, `si`, `no`. `buscar_en_mis_cosas` lo lee (y lo
    /// guarda al preguntar) de la carpeta de datos; aqui va para saberlo.
    pub documentos_a_la_nube: String,
}

/// **Quien contestaria ahora**: Claude o DeepSeek.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MotorIa {
    /// `claude`, `deepseek`.
    pub proveedor: String,
    /// «Claude Haiku 5.5».
    pub nombre: String,
    /// El modelo que se pide a la API.
    pub modelo: String,
    /// Si hay clave en el Llavero.
    pub con_clave: bool,
}

/// **Quien contesta** (Windows, `nube::eleccion_con`), con `hay_clave`
/// aparte para probarlo. Lo de los ajustes si es un proveedor; si no
/// —vacio, o el `local` de cuando habia modelo en este Mac—, el primero que
/// tenga clave guardada, y sin ninguna, Claude (la ventana pide entonces su
/// clave).
pub fn eleccion_con(motor: &str, hay_clave: impl Fn(Proveedor) -> bool) -> Proveedor {
    Proveedor::por_id(motor).unwrap_or_else(|| {
        Proveedor::TODOS
            .into_iter()
            .find(|p| hay_clave(*p))
            .unwrap_or(Proveedor::Claude)
    })
}

/// Lo elegido, para la llamada con IA (`llamada_ia`).
pub(crate) fn eleccion_publica(motor: &str) -> Proveedor {
    eleccion(motor)
}

/// Lo elegido con las claves del Llavero (ver [`eleccion_con`]).
fn eleccion(motor: &str) -> Proveedor {
    eleccion_con(motor, |p| claves::leer(p).is_some())
}

/// El aviso de que falta la clave de `p`: que hacer y donde se saca.
pub fn falta_la_clave(p: Proveedor) -> String {
    format!(
        "Falta la clave de {}: pégala en Ajustes → Asistente (se saca en {}).",
        p.nombre(),
        p.pagina_de_claves()
    )
}

/// **El motor de vision para pasar una hoja** (`motor_de_vision` de
/// Windows): la nube de los ajustes, en modo ligero (sin pensar). `None`:
/// sin clave o sin HTTPS.
fn motor_de_vision(nucleo: &Nucleo) -> Option<Arc<dyn Motor>> {
    if !pindesk_ia::nube::http::hay_transporte() {
        return None;
    }
    match nube_elegida(nucleo) {
        Some((p, clave)) => Some(Arc::new(MotorNube::nuevo(p, clave).pensando(false)) as Arc<dyn Motor>),
        None => crate::cuenta::motor_por_el_servidor().map(|m| Arc::new(m.pensando(false)) as Arc<dyn Motor>),
    }
}

/// **Quien contestaria con estos ajustes.** Mira el Llavero: fuera del hilo
/// principal.
#[uniffi::export]
pub fn ia_que_motor(ajustes: AjustesIa) -> MotorIa {
    if ajustes.motor == crate::ia_apple::ID
        && let Some(m) = crate::ia_apple::motor(0)
    {
        return MotorIa {
            proveedor: crate::ia_apple::ID.into(),
            nombre: m.nombre().into(),
            modelo: String::new(),
            con_clave: false,
        };
    }
    let p = eleccion(&ajustes.motor);
    MotorIa {
        proveedor: p.id().into(),
        nombre: p.nombre().into(),
        modelo: p.modelo().into(),
        con_clave: claves::leer(p).is_some(),
    }
}

/// **«Probar»** la clave guardada de un proveedor: una llamada minima (unos
/// pocos tokens). `Ok` con la frase para ensenar; el error, en palabras.
/// Es una peticion de red: fuera del hilo principal.
#[uniffi::export]
pub fn ia_probar_clave(proveedor_id: String) -> Result<String, ErrorNucleo> {
    let p = Proveedor::por_id(&proveedor_id).ok_or_else(|| ErrorNucleo::Argumento {
        detalle: format!("proveedor desconocido: {proveedor_id:?}"),
    })?;
    let clave = claves::leer(p).ok_or_else(|| ErrorNucleo::Asistente {
        detalle: format!("no hay clave de {} guardada", p.nombre()),
    })?;
    pindesk_ia::nube::probar(p, &clave).map_err(|detalle| ErrorNucleo::Asistente { detalle })
}

/// Una foto para que la mire el modelo (ya reducida por Swift a ~768 px).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FotoIa {
    pub bytes: Vec<u8>,
    /// `image/png`, `image/jpeg`.
    pub mime: String,
}

/// Un fichero adjunto a la conversacion (lo que se puede leer o calcar).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AdjuntoIa {
    /// Como lo ve el usuario (y como lo nombra el modelo).
    pub nombre: String,
    pub ruta: String,
}

/// **Lo que se le pide** en un turno.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PeticionIa {
    /// Lo dicho antes, del mas antiguo al mas nuevo (solo texto).
    pub historial: Vec<MensajeIa>,
    pub pedido: String,
    pub foto: Option<FotoIa>,
    /// Todos los adjuntos de la conversacion, el ultimo al final.
    pub adjuntos: Vec<AdjuntoIa>,
    /// La hoja de trabajo de la conversacion (JSON de
    /// `HojaDeTrabajo::a_json`), o vacio la primera vez.
    pub hoja: String,
    /// El huso de quien pregunta (ms que se suman a UTC para la hora
    /// local): «mañana a las 10».
    pub desfase_ms: i64,
}

/// Un rango de paginas, de 1 en adelante, ambos incluidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct RangoPaginas {
    pub desde: u32,
    pub hasta: u32,
}

/// **Las manos del asistente en la app**: lo implementa Swift. Se le llama
/// desde el hilo del turno (no el principal) y puede esperar.
#[uniffi::export(foreign)]
pub trait AppIa: Send + Sync {
    /// Pregunta al usuario (en la burbuja, con «Sí» y «No») y espera.
    /// `true`: si. Sin respuesta (parado, ventana cerrada) es un no.
    fn confirmar(&self, pregunta: String) -> bool;
    /// Hace un pedido del protocolo (`{"pindesk":1,"accion":...}`), como si
    /// llegara de `pindesk://`. `None`: hecho; si no, el motivo.
    fn pedido(&self, json: String) -> Option<String>;
    /// El texto de un PDF o una imagen (la capa de texto o Vision). `paginas`
    /// vacio: todas.
    fn leer_texto(&self, ruta: String, paginas: Vec<RangoPaginas>) -> Result<String, ErrorNucleo>;
    /// **Los ojos**: pinta la vista con el pintor del lienzo y devuelve el
    /// PNG (`None` si no se pudo). Ver [`super::ojos`].
    fn pintar_vista(&self, vista: super::ojos::VistaParaPintar) -> Option<Vec<u8>>;
    /// Lo que mide cada hoja de un PDF (PDFKit: la caja que se ve, ya
    /// girada). Vacio si no se pudo abrir.
    fn paginas_de_pdf(&self, ruta: String) -> Vec<MedidaPagina>;
    /// La hoja `pagina` (desde 0) de un PDF pintada a `ancho` pixeles, en
    /// PNG (`None` si no se pudo).
    fn pintar_pagina(&self, ruta: String, pagina: u32, ancho: u32) -> Option<Vec<u8>>;
    /// **Las palabras de una imagen** (Vision) con su sitio en pixeles, en
    /// orden de lectura. `imagen`: los bytes (PNG, JPEG...).
    fn palabras_de_imagen(&self, imagen: Vec<u8>) -> Vec<PalabraLeida>;
    /// **Exporta un archivo** a `formato` (pdf, png, docx...) con la hoja
    /// de compartir comun, dejando lo hecho en `carpeta`. Las rutas hechas.
    fn exportar(&self, ruta: String, formato: String, carpeta: String) -> Result<Vec<String>, ErrorNucleo>;
}

/// Lo que mide una hoja de un PDF, en puntos.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct MedidaPagina {
    pub ancho: f32,
    pub alto: f32,
}

/// Una palabra leida por el OCR, con su caja en pixeles de la imagen (y
/// abajo) y el numero de su renglon.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PalabraLeida {
    pub texto: String,
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    pub renglon: u32,
}

/// Lo que el Mac aun no hace (anotar con la nube, las acciones del chat y
/// la web de PixPin):
/// no se le ofrece al modelo. Las de documentos (tabla de una
/// foto, anotar, buscar en un documento, abrir por su nombre, exportar), si
/// (`documentos_acciones`), pero solo con la app (Swift pinta y lee). Editar el
/// lienzo y las figuras guardadas, solo `en_chat` (fuera de una conversacion
/// no hay lienzo que editar).
fn el_mac_lo_hace(nombre: &str, en_chat: bool) -> bool {
    use pindesk_ia::acciones;
    if nombre == pindesk_ia::figuras::NOMBRE || pindesk_ia::edicion::herramientas().iter().any(|h| h.nombre == nombre) {
        return en_chat;
    }
    if nombre == pindesk_ia::hoja::NOMBRE {
        return en_chat;
    }
    // Los lienzos del chat (listar, crear, pasar a otro) y sus carpetas de
    // paginas, solo en una conversacion.
    if acciones::es_de_lienzos(nombre) {
        return en_chat;
    }
    // La web de PixPin (para DeepSeek) ya va por el HTTPS de Swift sin
    // seguir redirecciones (`nube::http::bajar_web`, [`web_del_mac`]).
    !(nombre == pindesk_ia::anotacion::NOMBRE || acciones::es_en_el_chat(nombre))
}

/// **La web de PixPin** (buscar en internet y leer paginas, Windows
/// `ejecutor::web`): el GET por el transporte de la app sin seguir
/// redirecciones; un PDF de la web, por su capa de texto.
fn web_del_mac(a: &AccionApp) -> Result<String, String> {
    let pdf = |bytes: &[u8]| -> Result<String, String> {
        pindesk_pdf::texto::de_bytes(bytes)
            .map(|p| p.into_iter().map(|p| p.texto).collect::<Vec<_>>().join("\n\n"))
            .map_err(|_| "ese PDF no trae texto que se pueda leer".to_string())
    };
    pindesk_ia::web::hacer(
        a,
        &pindesk_ia::web::Lector {
            red: &pindesk_ia::web::Internet,
            pdf: &pdf,
            al_leer: &|_| {},
            clave_brave: pindesk_ia::web::clave_brave(),
        },
    )
}

pub(crate) fn es_imagen(ruta: &str) -> bool {
    Path::new(ruta)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "tif" | "tiff" | "heic"))
}

/// Si el pedido es «copia/dibuja esto» con una imagen: solo calcar
/// (Windows, `acciones::es_para_calcar`).
fn es_para_calcar(pedido: &str, con_imagen: bool) -> bool {
    let q = pindesk_ia::acciones::normalizar(pedido);
    let palabras: Vec<&str> = q.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
    con_imagen
        && pindesk_ia::seleccion::pide_la_imagen(&palabras)
        && !pindesk_ia::seleccion::pide_una_tabla(&palabras)
        && !pindesk_ia::seleccion::pide_pegar_o_recortar(&palabras)
}

/// **Las herramientas de este turno** (fuera de una conversacion).
#[cfg(test)]
pub(crate) fn herramientas_del_turno(pedido: &str, con_imagen: bool, adjuntos: bool, nube: bool) -> Vec<Herramienta> {
    herramientas_del_turno_en(pedido, con_imagen, adjuntos, nube, false)
}

/// Las de este turno; `en_chat`: en una conversacion, con su lienzo.
pub(crate) fn herramientas_del_turno_en(pedido: &str, con_imagen: bool, adjuntos: bool, nube: bool, en_chat: bool) -> Vec<Herramienta> {
    let mut h = if nube && !es_para_calcar(pedido, con_imagen) {
        pindesk_ia::herramientas::catalogo()
    } else {
        pindesk_ia::seleccion::para_el_pedido(pedido, con_imagen)
    };
    if adjuntos && !es_para_calcar(pedido, con_imagen) && !h.iter().any(|x| x.nombre == pindesk_ia::herramientas::OCR) {
        h.extend(
            pindesk_ia::herramientas::catalogo_base()
                .into_iter()
                .filter(|x| x.nombre == pindesk_ia::herramientas::OCR),
        );
    }
    h.retain(|x| el_mac_lo_hace(&x.nombre, en_chat));
    // Nunca mas de 128 (Windows 018a9f26): lo que no cabe se pide con
    // `mas_acciones`, que el turno atiende con `Opciones::mas`.
    let todas = h.clone();
    pindesk_ia::mas_acciones::con_mas(h, &todas, pindesk_ia::mas_acciones::TOPE)
}

/// **Un turno con los ajustes**: elige el motor, piensa si toca, usa las
/// herramientas y las acciones de la app y va contando lo que pasa a
/// `oyente` (en tandas) hasta acabar o hasta que `corte` lo pare.
/// `nucleo`: la carpeta de datos (para las tareas por su nombre); sin ella
/// las tareas solo se pueden apuntar en el Inbox.
#[uniffi::export]
pub fn ia_turno(
    ajustes: AjustesIa,
    peticion: PeticionIa,
    nucleo: Option<Arc<Nucleo>>,
    app: Arc<dyn AppIa>,
    oyente: Arc<dyn OyenteIa>,
    corte: Arc<CorteIa>,
) -> Result<RespuestaIa, ErrorNucleo> {
    let pedido = peticion.pedido.trim().to_string();
    if pedido.is_empty() {
        return Err(ErrorNucleo::Argumento {
            detalle: "el pedido esta vacio".into(),
        });
    }
    let (motor, nombre) = motor_del_turno(&ajustes, &pedido)?;
    // En la nube lo apaga `MotorNube::pensando`; las opciones del turno lo
    // saben tambien.
    let pensar = pindesk_ia::complejidad::decidir(ajustes.pensar, &pedido);
    // Con Jev, el rapido o el fuerte segun el pedido (Windows e51da39).
    let motor = match nucleo.as_deref() {
        Some(n) if motor.ventana_propia().is_none() => {
            let conversacion: Vec<(bool, String)> =
                peticion.historial.iter().map(|m| (m.del_usuario, m.texto.clone())).collect();
            crate::jev::modelo::segun_jev(n.ruta(), "", motor, eleccion(&ajustes.motor), pensar, &pedido, &conversacion)
        }
        _ => motor,
    };
    let entorno = Entorno::de(motor.as_ref(), nombre, pensar, None);
    let mut ejecutor = EjecutorDelMac::nuevo(peticion.adjuntos.clone(), peticion.desfase_ms)
        .con_app(app)
        .con_nucleo(nucleo)
        .en_la_nube(true);
    turno_con(motor.as_ref(), &entorno, peticion, &mut ejecutor, oyente.as_ref(), &corte)
}

/// **El motor de este turno** y su nombre: la nube elegida con su clave.
/// Sin ella (falta la clave o el HTTPS), una orden simple del camino rapido
/// («apunta pan», «¿que tengo pendiente?») se hace igual con [`SinMotor`]
/// (Windows, `asistente::rapido::motor_o_sin`); lo demas es `Err`, con el
/// aviso para el usuario.
pub(crate) fn motor_del_turno(a: &AjustesIa, pedido: &str) -> Result<(Arc<dyn Motor>, String), ErrorNucleo> {
    let p = eleccion(&a.motor);
    // La IA de Apple, si se eligio o si no hay otra.
    if (a.motor == crate::ia_apple::ID
        || (claves::leer(p).is_none() && crate::cuenta::motor_por_el_servidor().is_none()))
        && let Some(m) = crate::ia_apple::motor(crate::ia_apple::VENTANA_DEL_ASISTENTE)
    {
        let nombre = m.nombre().to_string();
        return Ok((m, nombre));
    }
    match motor_de_la_nube(a, p, pedido) {
        Ok(m) => Ok((m, p.nombre().to_string())),
        Err(aviso) if es_orden_rapida(pedido) => {
            Ok((Arc::new(SinMotor(aviso)), p.nombre().to_string()))
        }
        Err(detalle) => Err(ErrorNucleo::Asistente { detalle }),
    }
}

/// Si `pedido` es una orden del camino rapido. Solo para saberlo: la hora
/// exacta no cambia eso.
fn es_orden_rapida(pedido: &str) -> bool {
    pindesk_ia::rapido::interpretar(pedido.trim(), Momento::de_ms_locales(crate::ahora_ms())).is_some()
}

/// **Si `pedido` es una orden simple** del camino rapido («apunta pan»,
/// «¿que tengo pendiente?»): se hace sin modelo y, por eso, tambien sin
/// clave de la nube (Windows, `asistente::rapido::es_orden`).
#[uniffi::export]
pub fn ia_es_orden_rapida(pedido: String) -> bool {
    es_orden_rapida(&pedido)
}

fn motor_de_la_nube(a: &AjustesIa, p: Proveedor, pedido: &str) -> Result<Arc<dyn Motor>, String> {
    // Sin clave propia, con la cuenta: Claude por el servidor de PinDesk
    // (Windows `asistente/nube.rs`).
    let motor = match claves::leer(p) {
        Some(clave) => MotorNube::nuevo(p, clave),
        None => crate::cuenta::motor_por_el_servidor().ok_or_else(|| falta_la_clave(p))?,
    };
    if !pindesk_ia::nube::http::hay_transporte() {
        return Err(format!("No hay conexion con {} desde esta app (falta el HTTPS del sistema).", p.nombre()));
    }
    let pensar = pindesk_ia::complejidad::decidir(a.pensar, pedido);
    Ok(Arc::new(motor.pensando(pensar)))
}

/// **El «motor» cuando no hay ninguno** (Windows, `rapido::SinMotor`): el
/// camino rapido no lo necesita y, si hiciera falta, dice por que no hay.
pub(crate) struct SinMotor(pub String);

impl Motor for SinMotor {
    fn completar(
        &self,
        _: &pindesk_ia::motor::Peticion,
        _: &mut dyn FnMut(&pindesk_ia::motor::Trozo) -> Seguir,
    ) -> Result<pindesk_ia::motor::Respuesta, pindesk_ia::ErrorIa> {
        Err(pindesk_ia::ErrorIa::Nube(self.0.clone()))
    }
}

/// Como va el turno (lo que no es la peticion).
pub(crate) struct Entorno {
    pub nombre: String,
    pub nube: bool,
    pub pensar: bool,
    pub ventana: u32,
    pub cada: Duration,
    /// El motor con el que se guarda en segundo plano lo que el reinicio
    /// deja de mandar a la memoria de largo plazo (el del turno).
    pub guardar_con: Option<Arc<dyn Motor>>,
}

impl Entorno {
    /// Lo de siempre con Claude o DeepSeek; con un motor al que le cabe poco
    /// ([`Motor::ventana_propia`]), su ventana y lo justo.
    pub(crate) fn de(motor: &dyn Motor, nombre: String, pensar: bool, guardar_con: Option<Arc<dyn Motor>>) -> Entorno {
        let propia = motor.ventana_propia();
        Entorno {
            nombre,
            nube: propia.is_none(),
            // Planear es otra peticion: con un tope al dia, no se gasta en eso.
            pensar: pensar && propia.is_none(),
            ventana: propia.unwrap_or(VENTANA_NUBE),
            cada: Duration::from_millis(super::CADA_TANDA_MS),
            guardar_con: guardar_con.filter(|_| propia.is_none()),
        }
    }
}

/// Lo que se va juntando de los eventos (Windows, `turno::Recogido`).
#[derive(Default)]
pub(crate) struct Recogido {
    pensamiento: String,
    segundos: Option<f32>,
    plan: Option<Plan>,
    herramientas: Vec<String>,
    usadas: Vec<HerramientaUsada>,
    reinicio: bool,
}

/// **El turno con cualquier motor** (las pruebas usan uno guionado): lo
/// que pasa se cuenta a `oyente` (el texto, en tandas).
pub(crate) fn turno_con(
    motor: &dyn Motor,
    entorno: &Entorno,
    peticion: PeticionIa,
    ejecutor: &mut EjecutorDelMac,
    oyente: &dyn OyenteIa,
    corte: &CorteIa,
) -> Result<RespuestaIa, ErrorNucleo> {
    let mut tanda = Tanda::nueva(entorno.cada);
    let extra = Extra {
        cortado: corte.cortado(),
        ..Default::default()
    };
    let r = turno_nucleo(motor, entorno, peticion, ejecutor, extra, &mut |e| {
        match e {
            Evento::Texto(t) => {
                if let Some(t) = tanda.meter(t) {
                    oyente.texto(t);
                }
            }
            Evento::Pensando(t) => oyente.pensando(t.clone()),
            Evento::Llamando(n) => {
                if let Some(t) = tanda.soltar() {
                    oyente.texto(t);
                }
                oyente.llamando(n.clone());
            }
            Evento::Resultado { nombre, ok, texto } => {
                if let Some(t) = tanda.soltar() {
                    oyente.texto(t);
                }
                oyente.herramienta(HerramientaUsada {
                    nombre: nombre.clone(),
                    ok: *ok,
                    resumen: texto.clone(),
                });
            }
            _ => {}
        }
        if corte.cortado() { Seguir::Parar } else { Seguir::Si }
    });
    if let Some(t) = tanda.soltar() {
        oyente.texto(t);
    }
    r.map(|(respuesta, _)| respuesta)
}

/// Lo que el turno en una conversacion anade a la peticion.
#[derive(Default)]
pub(crate) struct Extra {
    /// Donde busca `buscar_historial` (las notas del chat y lo pensado); sin
    /// ellas, los mensajes del historial.
    pub fuentes: Option<Vec<Fuente>>,
    /// Ya se paro antes de empezar: ni se llama al motor.
    pub cortado: bool,
    /// **La memoria de largo plazo** (Windows, 22-oct): con la nube, el
    /// perfil y el indice en el sistema y la herramienta `memoria`.
    pub largo_plazo: Option<pindesk_ia::memoria::Memoria>,
    /// **Lo que el usuario escribe mientras trabaja** (Windows, 25-oct):
    /// se mira antes de cada vuelta (`Opciones::entrantes`).
    pub entrantes: Option<Arc<dyn Fn() -> Vec<String> + Send + Sync>>,
    /// **De que va el chat** donde se le habla (`ficha_del_chat`).
    pub ficha: Option<String>,
}

/// Lo que sale del turno ademas de la respuesta.
pub(crate) struct Detalle {
    /// Si el contexto se reinicio: desde que mensaje del historial (su
    /// posicion entre los que no estan en blanco) sigue la conversacion.
    pub primero: Option<usize>,
    /// Lo que se guarda con la respuesta (`<nota>.asistente.json`).
    pub registro: pindesk_ia::hoja_trabajo::Registro,
    /// Como acabo el turno (`EnVivo::acabar`).
    pub fin: Result<pindesk_ia::agente::Final, String>,
}

/// **El turno**: prepara el historial (desde el ultimo reinicio, los
/// ultimos, recortados), piensa si toca, usa las herramientas y reescribe
/// la hoja. Cada evento va a `al_evento`, que puede parar.
pub(crate) fn turno_nucleo(
    motor: &dyn Motor,
    entorno: &Entorno,
    peticion: PeticionIa,
    ejecutor: &mut EjecutorDelMac,
    extra: Extra,
    al_evento: &mut dyn FnMut(&Evento) -> Seguir,
) -> Result<(RespuestaIa, Detalle), ErrorNucleo> {
    let pedido = peticion.pedido.trim().to_string();
    let en_chat = ejecutor.chat.is_some();
    // Con la nube, lo hallado lleva su fecha y hora al minuto (Windows).
    if entorno.nube {
        ejecutor.citas.desfase_ms = Some(peticion.desfase_ms);
    }
    let mut hoja = serde_json::from_str::<Value>(&peticion.hoja)
        .ok()
        .and_then(|v| HojaDeTrabajo::de_json(&v).ok())
        .unwrap_or_default();
    let vacia = |hoja: String| RespuestaIa {
        texto: String::new(),
        herramientas: Vec::new(),
        lienzo: None,
        pensamiento: String::new(),
        segundos_pensando: None,
        motor: entorno.nombre.clone(),
        hoja,
        citas: Vec::new(),
    };
    if extra.cortado {
        let r = vacia(peticion.hoja.clone());
        let registro = pindesk_ia::hoja_trabajo::Registro {
            pensamiento: String::new(),
            segundos: None,
            plan: None,
            hoja,
            reinicio: false,
        };
        let fin = Ok(pindesk_ia::agente::Final {
            texto: String::new(),
            herramientas_hechas: 0,
            reintentos: 0,
            cortado: true,
        });
        return Ok((r, Detalle { primero: None, registro, fin }));
    }
    let con_imagen = peticion.foto.is_some() || peticion.adjuntos.iter().any(|a| es_imagen(&a.ruta));
    let herramientas = herramientas_del_turno_en(&pedido, con_imagen, !peticion.adjuntos.is_empty(), entorno.nube, en_chat);

    // La conversacion: los ultimos, recortados (el historial ya viene desde
    // el ultimo reinicio).
    let anteriores: Vec<(bool, String)> = peticion
        .historial
        .iter()
        .filter(|m| !m.texto.trim().is_empty())
        .map(|m| {
            let largo = if entorno.nube { LARGO_NUBE } else { LARGO };
            (m.del_usuario, m.texto.chars().take(largo).collect::<String>())
        })
        .collect();
    let desde = anteriores.len().saturating_sub(if entorno.nube { ULTIMOS_NUBE } else { ULTIMOS });
    let anteriores = &anteriores[desde..];
    let fuentes: Vec<Fuente> = extra.fuentes.unwrap_or_else(|| {
        anteriores
            .iter()
            .enumerate()
            .map(|(i, (u, t))| Fuente {
                etiqueta: format!("#{} {}", i + 1, if *u { "usuario" } else { "asistente" }),
                texto: t.clone(),
            })
            .collect()
    });
    let con_hora = if entorno.nube {
        format!("{pedido}{}", nota_de_ahora(crate::ahora_ms(), peticion.desfase_ms))
    } else {
        pedido.clone()
    };
    let nuevo = match &peticion.foto {
        Some(f) => Mensaje::usuario_con_imagen(con_hora, f.bytes.clone(), &f.mime),
        None => Mensaje::usuario(con_hora),
    };
    // La memoria de largo plazo, solo con la nube (el local no se toca):
    // cuenta en la ventana como lo demas.
    let largo_plazo = extra.largo_plazo.filter(|_| entorno.nube);
    let bloque = super::memoria::bloque(largo_plazo.as_ref());
    let base = pindesk_ia::memoria::con_memoria(&agente::instrucciones(), &bloque);
    let base = match &extra.ficha {
        Some(f) => format!("{base}\n\n{f}"),
        None => base,
    };
    let sistema = contexto::sistema_con_hoja(&base, &hoja, None);
    let mut con_buscar = herramientas.clone();
    con_buscar.push(contexto::herramienta_buscar());
    if largo_plazo.is_some() {
        con_buscar.push(pindesk_ia::memoria::herramienta());
    }
    let preparado = contexto::preparar(sistema, anteriores, nuevo, &con_buscar, entorno.ventana, contexto::RESERVA_RESPUESTA);
    let primero = preparado.reiniciado.then_some(desde + preparado.primero);
    if preparado.reiniciado {
        hoja.reinicios += 1;
        // Lo que se deja de mandar, a la memoria sin esperar.
        if let (Some(m), Some(motor)) = (&largo_plazo, &entorno.guardar_con) {
            let olvidado = anteriores[..preparado.primero.min(anteriores.len())].to_vec();
            super::memoria::guardar_en_segundo_plano(motor.clone(), m.clone(), olvidado);
        }
    }
    let mut historial = preparado.historial;
    // El lienzo destino, resumido (tipos, #id, cajas, colores, textos) al
    // final del pedido: solo si el pedido es de dibujar o editar y hay
    // lienzo (`pindesk_ia::edicion`). Con ojos (en una conversacion, con un
    // modelo que ve imagenes), «corrige», «alinea», «¿que falta?» llevan
    // ademas la vista.
    let ojos = en_chat && motor.ve_imagenes();
    let mirar = pindesk_ia::ojos::pide_mirar(&pedido);
    let de_lienzo = pindesk_ia::edicion::viene_a_cuento(&pedido) || mirar;
    if de_lienzo
        && let Some(r) = ejecutor.resumen_del_lienzo()
    {
        pindesk_ia::edicion::anadir_resumen(&mut historial, &r);
        if ojos
            && mirar
            && let Ok(v) = pindesk_ia::agente::Ejecutor::ver(ejecutor, &pindesk_ia::ojos::Mirada::default())
        {
            poner_vista(&mut historial, &v);
        }
    }

    let buscar = |c: &str| contexto::buscar(&fuentes, c, 3);
    let todas: Vec<Herramienta> = pindesk_ia::herramientas::catalogo()
        .into_iter()
        .filter(|h| el_mac_lo_hace(&h.nombre, en_chat) && (entorno.nube || !pindesk_ia::acciones::es_solo_nube(&h.nombre)))
        .collect();
    let ahora = Momento::de_ms_locales(crate::ahora_ms() + peticion.desfase_ms);
    // El critico de respaldo (Sonnet), solo si hay revision; el jefe, con
    // la nube, para lo complejo o de varias partes (lo decide
    // `orquesta::conviene` en el turno).
    let nucleo = ejecutor.nucleo.clone();
    let critico = nucleo.as_deref().filter(|_| ojos && de_lienzo && entorno.nube).and_then(critico);
    let jefe = nucleo.as_deref().filter(|_| entorno.nube).and_then(jefe);
    let entrantes = extra.entrantes.clone();
    let recoger = move || entrantes.as_ref().map(|f| f()).unwrap_or_default();
    let opciones = Opciones {
        planificar: entorno.pensar,
        pensar: entorno.pensar,
        hoja: Some(&hoja),
        ventana: entorno.ventana,
        buscar: (preparado.reiniciado || hoja.reinicios > 0).then_some(&buscar as &dyn Fn(&str) -> String),
        ampliar: Some(&todas[..]),
        mas: Some(&todas[..]),
        rapido: Some(ahora),
        ojos,
        // Con la nube, las rondas de la revision con rubrica (Windows,
        // `revisiones`); el local ni mira ni revisa.
        revisar: if ojos && entorno.nube { agente::REVISIONES_DE_SERIE } else { 0 },
        memoria: largo_plazo.as_ref(),
        critico: critico.as_deref(),
        // Comprobar antes de contestar (rendirse, varias partes, algo que
        // fallo): con la nube; el local no se toca.
        repasar: entorno.nube,
        jefe: jefe.as_deref(),
        entrantes: extra.entrantes.is_some().then_some(&recoger as &dyn Fn() -> Vec<String>),
    };

    let mut recogido = Recogido::default();
    // El diario del asistente (Windows, fase 1: medir).
    let empezo = std::time::Instant::now();
    let mut apunte = pindesk_ia::diario::Entrada {
        cuando: crate::ahora_ms(),
        motor: nombre_corto(&entorno.nombre, entorno.nube).to_string(),
        pedido: pindesk_ia::diario::recortar(&pedido),
        ..Default::default()
    };
    let mut dicho = String::new();
    let resultado = agente::turno_con(motor, &mut historial, &herramientas, ejecutor, &opciones, &mut |e| {
        apuntar_evento(&mut apunte, &mut dicho, &e);
        match &e {
            Evento::Pensando(t) => recogido.pensamiento.push_str(t),
            Evento::PensoListo { segundos } => *recogido.segundos.get_or_insert(0.0) += segundos,
            Evento::Peticion(p) => recogido.plan = Some(p.clone()),
            Evento::Reinicio { .. } => recogido.reinicio = true,
            Evento::Resultado { nombre, ok, texto } => {
                if *ok {
                    recogido.herramientas.push(nombre.clone());
                }
                recogido.usadas.push(HerramientaUsada {
                    nombre: nombre.clone(),
                    ok: *ok,
                    resumen: texto.clone(),
                });
            }
            _ => {}
        }
        al_evento(&e)
    });
    apunte.segundos = empezo.elapsed().as_secs_f32();
    apunte.se_rindio = agente::parece_rendirse(&dicho);
    apunte.fallo = resultado.is_err();
    apunte.cortado = resultado.as_ref().is_ok_and(|f| f.cortado);
    if let Some(n) = &nucleo {
        let _ = pindesk_ia::diario::apuntar(&n.ruta().join(DIARIO), &apunte);
    }
    let fin = match resultado {
        Ok(f) => f,
        Err(e) => {
            let detalle = agente::para_el_usuario(&e);
            // Lo que falta, apuntado en la hoja (Windows: «un turno que
            // falla deja lo que falta en la hoja»).
            let plan = recogido.plan.clone().unwrap_or_else(|| Plan::por_omision(&pedido));
            hoja.reescribir(
                &plan,
                &ResumenDelTurno {
                    herramientas: recogido.herramientas.clone(),
                    respuesta: String::new(),
                    incompleto: true,
                    pensamiento: recogido.pensamiento.clone(),
                },
            );
            if en_chat {
                // En una conversacion el fallo tambien se guarda con su nota.
                let registro = pindesk_ia::hoja_trabajo::Registro {
                    pensamiento: recogido.pensamiento.clone(),
                    segundos: recogido.segundos,
                    plan: recogido.plan.clone(),
                    hoja,
                    reinicio: preparado.reiniciado || recogido.reinicio,
                };
                let mut r = vacia(registro.hoja.a_json().to_string());
                r.herramientas = recogido.usadas;
                r.lienzo = ejecutor.lienzo();
                return Ok((r, Detalle { primero, registro, fin: Err(detalle) }));
            }
            return Err(ErrorNucleo::Asistente { detalle });
        }
    };
    // La hoja reescrita con lo que entendio y lo que paso.
    let plan = recogido.plan.clone().unwrap_or_else(|| Plan::por_omision(&pedido));
    let incompleto = fin.cortado || fin.texto.starts_with("No he sabido") || fin.texto.starts_with("Hecho en parte");
    hoja.reescribir(
        &plan,
        &ResumenDelTurno {
            herramientas: recogido.herramientas,
            respuesta: fin.texto.clone(),
            incompleto,
            pensamiento: recogido.pensamiento.clone(),
        },
    );
    let lienzo = ejecutor.lienzo();
    let citas = ejecutor
        .citas
        .citadas(&fin.texto)
        .into_iter()
        .map(|c| CitaIa {
            numero: c.numero as u32,
            titulo: c.titulo(),
            pedido: c.pedido().to_string(),
        })
        .collect();
    let respuesta = RespuestaIa {
        citas,
        texto: fin.texto.clone(),
        herramientas: recogido.usadas,
        lienzo,
        segundos_pensando: recogido.segundos.filter(|_| !recogido.pensamiento.trim().is_empty()),
        pensamiento: recogido.pensamiento.clone(),
        motor: entorno.nombre.clone(),
        hoja: hoja.a_json().to_string(),
    };
    let registro = pindesk_ia::hoja_trabajo::Registro {
        pensamiento: recogido.pensamiento,
        segundos: recogido.segundos,
        plan: recogido.plan,
        hoja,
        reinicio: preparado.reiniciado || recogido.reinicio,
    };
    Ok((respuesta, Detalle { primero, registro, fin: Ok(fin) }))
}

/// **El diario del asistente** en la carpeta de datos (`pindesk_ia::diario`,
/// el mismo nombre que Windows): solo en este equipo, para medir.
pub const DIARIO: &str = "diario-del-asistente.jsonl";

/// El nombre corto del motor para el diario: «Claude Haiku», «DeepSeek»,
/// «Local» (Windows, `nube::nombre_corto`).
fn nombre_corto(nombre: &str, nube: bool) -> &'static str {
    if nombre.starts_with("Apple") {
        "Apple"
    } else if !nube {
        "Local"
    } else if nombre.to_lowercase().contains("deepseek") {
        "DeepSeek"
    } else {
        "Claude Haiku"
    }
}

/// Lo que un evento cuenta para el diario (Windows, `turno::apuntar_evento`).
fn apuntar_evento(a: &mut pindesk_ia::diario::Entrada, dicho: &mut String, e: &Evento) {
    use pindesk_ia::orquesta::EstadoTarea;
    match e {
        Evento::Texto(t) => dicho.push_str(t),
        Evento::Resultado { ok: true, .. } => a.herramientas_ok += 1,
        Evento::Resultado { ok: false, .. } => a.herramientas_error += 1,
        Evento::Llamando(n) if n == "repasar" => a.repasos += 1,
        Evento::Llamando(n) if n == "jefe:planear" => a.jefe = true,
        // La lista del jefe o la de pasos del turno: que hubo jefe lo dice
        // «jefe:planear», no la lista.
        Evento::Tareas(t) => {
            a.tareas = t.len();
            a.tareas_hechas = t.iter().filter(|x| x.estado == EstadoTarea::Hecha).count();
            // Cada vuelta a corregir avisa una vez con su tarea «corrigiendo».
            a.correcciones += usize::from(t.iter().any(|x| x.estado == EstadoTarea::Corrigiendo));
        }
        _ => {}
    }
}

/// El proveedor de la nube elegido en los ajustes, con su clave.
fn nube_elegida(nucleo: &Nucleo) -> Option<(Proveedor, String)> {
    let a = pindesk_store::ajustes::cargar(&nucleo.ubicacion()).ok()?;
    let p = eleccion(&a.asistente.motor);
    Some((p, claves::leer(p)?))
}

/// **El critico de respaldo** de la revision con rubrica (Windows,
/// `nube::critico`): con Claude elegido y su clave, Sonnet con la misma
/// clave, sin pensar (solo puntua una vista). Entra solo si Haiku no da una
/// nota que se lea o ya suspendio dos veces. Con DeepSeek, ninguno.
fn critico(nucleo: &Nucleo) -> Option<Arc<dyn Motor>> {
    // Las pruebas nunca salen a la red.
    if cfg!(test) {
        return None;
    }
    let (p, clave) = nube_elegida(nucleo).filter(|(p, _)| *p == Proveedor::Claude)?;
    Some(Arc::new(
        MotorNube::nuevo(p, clave)
            .con_modelo(pindesk_ia::nube::claude::MODELO_CRITICO)
            .pensando(false),
    ))
}

/// **El jefe** (Windows, `nube::jefe`, `pindesk_ia::orquesta`): el modelo
/// fuerte del mismo proveedor y con la misma clave: Sonnet con Claude,
/// DeepSeek V4 Pro con DeepSeek. Piensa (planear y supervisar es donde mas
/// rinde).
fn jefe(nucleo: &Nucleo) -> Option<Arc<dyn Motor>> {
    if cfg!(test) {
        return None;
    }
    let (p, clave) = nube_elegida(nucleo)?;
    let modelo = match p {
        Proveedor::Claude => pindesk_ia::nube::claude::MODELO_CRITICO,
        Proveedor::DeepSeek => pindesk_ia::nube::deepseek::MODELO_PRO,
    };
    Some(Arc::new(MotorNube::nuevo(p, clave).con_modelo(modelo)))
}

// ---------------------------------------------------------------------------
// El ejecutor

/// **Lo que hace cada herramienta en el Mac.**
pub(crate) struct EjecutorDelMac {
    elementos: Vec<Value>,
    semilla: u64,
    adjuntos: Vec<AdjuntoIa>,
    desfase_ms: i64,
    app: Option<Arc<dyn AppIa>>,
    nucleo: Option<Arc<Nucleo>>,
    /// Si contesta la nube: buscar en los documentos pide permiso.
    nube: bool,
    /// Lo citado de los documentos en el turno.
    pub(crate) citas: pindesk_ia::documentos::Citas,
    /// En una conversacion: su lienzo (lo dibujado va alli, no a un
    /// `.excalidraw` suelto) y lo que hay que dejar en el chat.
    pub(crate) chat: Option<EnChat>,
    /// Las copias del lienzo que guardo la revision con rubrica
    /// (`guardar_version`), por su numero.
    versiones: Vec<Vec<pindesk_motor2d::Elemento>>,
    /// Por donde preguntar con opciones (`preguntar_usuario`): la burbuja
    /// de la conversacion. Sin el (la ventana del asistente, el MCP) no se
    /// ofrece.
    preguntar: Option<Preguntar>,
}

/// Hace al usuario una pregunta con opciones (`preguntar_usuario`) y espera.
pub(crate) type Preguntar = Arc<dyn Fn(&pindesk_ia::preguntar::Pregunta) -> pindesk_ia::preguntar::Contestada + Send + Sync>;

/// **El turno en una conversacion**: adonde va lo dibujado y lo que el
/// turno sabe del lienzo (`EjecutorDelChat` de Windows).
pub(crate) struct EnChat {
    pub nucleo: Arc<Nucleo>,
    pub chat: String,
    /// El lienzo nombrado con `@lienzo:` (su referencia).
    pub destino: Option<String>,
    /// Desde donde mide el modelo, lo elegido y lo ultimo que toco.
    pub ctx: pindesk_ia::edicion::Contexto,
    /// Si ya se pregunto al lienzo por su resumen (y con el, el marco).
    pub con_marco: bool,
    /// El lienzo del chat donde dibujo (su referencia): la respuesta lo
    /// apunta para su «Abrir lienzo».
    pub lienzo: Option<String>,
    /// Lo ultimo dibujado (el documento), para «guarda esto como figura».
    pub ultimo_dibujo: Option<String>,
    /// El texto entero de lo leido (OCR), para dejarlo en el chat.
    pub leidos: Vec<(AdjuntoIa, String)>,
    /// Todo lo que dibujo o toco este turno (la revision de los ojos lo
    /// mira: `Zona::Turno`).
    pub del_turno: Vec<u64>,
}

impl EnChat {
    /// Lo dibujado o editado pasa a ser «lo ultimo»; y el lienzo, el de la
    /// respuesta.
    fn apuntar(&mut self, ids: &[u64], referencia: Option<String>) {
        if !ids.is_empty() {
            self.ctx.ultimos = ids.to_vec();
            for id in ids {
                if !self.del_turno.contains(id) {
                    self.del_turno.push(*id);
                }
            }
        }
        if referencia.is_some() {
            self.lienzo = referencia;
        }
    }

    pub(crate) fn nuevo(nucleo: Arc<Nucleo>, chat: String, destino: Option<String>) -> EnChat {
        EnChat {
            nucleo,
            chat,
            destino,
            ctx: Default::default(),
            con_marco: false,
            lienzo: None,
            ultimo_dibujo: None,
            leidos: Vec::new(),
            del_turno: Vec::new(),
        }
    }
}

impl EjecutorDelMac {
    pub(crate) fn nuevo(adjuntos: Vec<AdjuntoIa>, desfase_ms: i64) -> EjecutorDelMac {
        EjecutorDelMac {
            elementos: Vec::new(),
            semilla: 0,
            adjuntos,
            desfase_ms,
            app: None,
            nucleo: None,
            nube: false,
            citas: Default::default(),
            chat: None,
            versiones: Vec::new(),
            preguntar: None,
        }
    }

    /// Las dudas con opciones, en la burbuja.
    pub(crate) fn con_preguntar(mut self, preguntar: Preguntar) -> EjecutorDelMac {
        self.preguntar = Some(preguntar);
        self
    }

    /// **Un trabajo en el lienzo de la conversacion** que no dibuja (copia,
    /// volver a una copia, comprobar).
    fn trabajo_en_el_lienzo(&self, trabajo: super::al_lienzo::Trabajo) -> Result<super::al_lienzo::Respuesta, String> {
        let c = self.chat.as_ref().ok_or("aqui no hay lienzo")?;
        super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &trabajo, None).map(|(r, _)| r)
    }

    /// **Los lienzos del chat** (Windows, 17-oct): listarlos, crear uno con
    /// nombre y pasar a trabajar en uno existente. Crear y usar cambian el
    /// destino del turno: lo que se dibuje, edite o mire despues va a ese
    /// lienzo.
    fn lienzos(&mut self, a: &AccionApp) -> Result<String, String> {
        use pindesk_ia::acciones::{ANADIR_A_CARPETA, CREAR_LIENZO, LIENZOS_DEL_CHAT, PAGINA_DE_CARPETA, USAR_LIENZO};
        use super::chat as ia_chat;
        if !self.nube {
            return Err("los lienzos del chat solo se manejan con el asistente de la nube".into());
        }
        let c = self.chat.as_ref().ok_or("aqui no hay lienzos")?;
        let (nucleo, chat) = (c.nucleo.clone(), c.chat.clone());
        let mensajes = nucleo.notas_de(&chat);
        let nombre = a.pedido.get("nombre").and_then(Value::as_str).unwrap_or("").trim().to_string();
        match a.herramienta {
            LIENZOS_DEL_CHAT => {
                let destino = c.destino.clone();
                let filas: Vec<String> = mensajes
                    .iter()
                    .filter(|m| ia_chat::es_lienzo(m))
                    .map(|m| {
                        let r = m.referencia.clone().unwrap_or_default();
                        let n = cuantas_cosas(&pindesk_proyecto::almacen::lienzo(nucleo.ruta(), &chat, &r));
                        let ahora = if destino.as_deref() == Some(r.as_str()) { " (trabajas en este)" } else { "" };
                        format!(
                            "- «{}»: {}{ahora}",
                            ia_chat::nombre_de_lienzo(m),
                            n.map_or("no se pudo leer".to_string(), |n| format!("{n} elementos"))
                        )
                    })
                    .collect();
                if filas.is_empty() {
                    return Ok("Este chat no tiene ningun lienzo todavia (crear_lienzo crea uno).".into());
                }
                Ok(format!("Lienzos de este chat:\n{}", filas.join("\n")))
            }
            CREAR_LIENZO => {
                if nombre.is_empty() {
                    return Err("falta el nombre del lienzo".into());
                }
                let m = nucleo
                    .crear_lienzo_con(chat.clone(), Some(nombre.clone()), |m| {
                        m.aparato = Some(ia_chat::APARATO.into());
                    })
                    .map_err(|e| format!("no se pudo crear el lienzo: {e}"))?;
                self.cambiar_de_lienzo(m.referencia.clone());
                Ok(format!(
                    "Creado el lienzo «{}» en este chat (vacio). Lo que dibujes, edites o mires con ver_lienzo ahora va a el.",
                    ia_chat::nombre_de_lienzo(&m)
                ))
            }
            USAR_LIENZO => {
                let i = ia_chat::lienzo_por_nombre(&mensajes, &nombre).ok_or_else(|| {
                    let hay: Vec<String> = mensajes.iter().filter(|m| ia_chat::es_lienzo(m)).map(ia_chat::nombre_de_lienzo).collect();
                    if hay.is_empty() {
                        format!("no hay ningun lienzo «{nombre}» en este chat (no tiene ninguno; crear_lienzo crea uno)")
                    } else {
                        format!("no hay ningun lienzo «{nombre}» en este chat; los que hay: {}", hay.join(", "))
                    }
                })?;
                let m = &mensajes[i];
                self.cambiar_de_lienzo(m.referencia.clone());
                let resumen = self.resumen_del_lienzo().unwrap_or_else(|| "Lienzo destino: vacio.".to_string());
                Ok(format!(
                    "Ahora trabajas en el lienzo «{}»: lo que dibujes, edites o mires con ver_lienzo va a el.\n{resumen}",
                    ia_chat::nombre_de_lienzo(m)
                ))
            }
            // Las carpetas de paginas: meter un lienzo y crear la pagina
            // siguiente, que pasa a ser el destino del turno (Windows).
            ANADIR_A_CARPETA => {
                let texto = |k: &str| a.pedido.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
                let carpeta = texto("carpeta");
                if carpeta.is_empty() {
                    return Err("falta el nombre de la carpeta".into());
                }
                let lienzo = texto("lienzo");
                let i = if lienzo.is_empty() {
                    c.destino.as_deref().and_then(|d| mensajes.iter().position(|m| m.referencia.as_deref() == Some(d)))
                } else {
                    ia_chat::lienzo_por_nombre(&mensajes, &lienzo)
                }
                .ok_or_else(|| {
                    if lienzo.is_empty() {
                        "no hay lienzo destino: di que lienzo (lienzos_del_chat los lista)".to_string()
                    } else {
                        format!("no hay ningun lienzo «{lienzo}» en este chat (lienzos_del_chat los lista)")
                    }
                })?;
                let hecho = crate::carpetas::anadir_por_nombre(&nucleo, &chat, &carpeta, &mensajes[i].id)
                    .map_err(|e| format!("no se pudo meter en la carpeta: {e}"))?;
                let lienzo = ia_chat::nombre_de_lienzo(&mensajes[i]);
                Ok(if hecho.ya_estaba {
                    format!("«{lienzo}» ya estaba en la carpeta «{}» como «{}».", hecho.nombre, hecho.titulo)
                } else {
                    format!(
                        "{}«{lienzo}» entra en la carpeta «{}» como «{}» ({} paginas).",
                        if hecho.creada { "Carpeta creada. " } else { "" },
                        hecho.nombre,
                        hecho.titulo,
                        hecho.paginas
                    )
                })
            }
            PAGINA_DE_CARPETA => {
                let carpeta = a.pedido.get("carpeta").and_then(Value::as_str).unwrap_or("").trim().to_string();
                let k = crate::carpetas::carpeta_por_nombre(&mensajes, &carpeta).ok_or_else(|| {
                    let hay: Vec<&str> = pindesk_proyecto::carpeta_de_paginas::carpetas_de(&mensajes)
                        .into_iter()
                        .map(|i| mensajes[i].nombre.as_str())
                        .collect();
                    if hay.is_empty() {
                        format!("no hay ninguna carpeta «{carpeta}» en este chat (anadir_a_carpeta crea una)")
                    } else {
                        format!("no hay ninguna carpeta «{carpeta}» en este chat; las que hay: {}", hay.join(", "))
                    }
                })?;
                let n = crate::carpetas::pagina_siguiente(&nucleo, &chat, &mensajes[k].id)
                    .map_err(|e| format!("no se pudo crear la pagina: {e}"))?;
                self.cambiar_de_lienzo(n.lienzo.referencia.clone());
                Ok(format!(
                    "Creada la pagina «{}» en la carpeta «{}» ({}). Lo que dibujes, edites o mires con ver_lienzo ahora va a ella.",
                    n.titulo,
                    mensajes[k].nombre,
                    if n.con_plantilla {
                        "con la plantilla de la ultima pagina, vacia"
                    } else {
                        "en blanco: la ultima pagina no tenia plantilla"
                    }
                ))
            }
            otra => Err(format!("«{otra}» aun no se puede hacer en PinDesk para Mac")),
        }
    }

    /// El destino del turno pasa a ser otro lienzo: lo que se sabia del
    /// anterior (su marco, lo elegido, lo ultimo tocado) ya no vale.
    fn cambiar_de_lienzo(&mut self, referencia: Option<String>) {
        let Some(c) = self.chat.as_mut() else { return };
        if referencia != c.destino {
            c.destino = referencia.clone();
            c.ctx = Default::default();
            c.con_marco = false;
            c.del_turno.clear();
            if referencia.is_some() {
                c.lienzo = referencia;
            }
        }
    }

    /// En una conversacion (con su lienzo).
    pub(crate) fn en_el_chat(mut self, chat: EnChat) -> EjecutorDelMac {
        self.chat = Some(chat);
        self
    }

    /// **El resumen del lienzo destino** para el modelo, al empezar el turno
    /// (`pindesk_ia::edicion::resumen`); se queda con el marco y lo elegido.
    /// `None` fuera de una conversacion o si el lienzo esta vacio.
    pub(crate) fn resumen_del_lienzo(&mut self) -> Option<String> {
        let c = self.chat.as_mut()?;
        let (r, _) = super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &super::al_lienzo::Trabajo::Resumir, None).ok()?;
        if let Some(ctx) = r.ctx {
            c.ctx = ctx;
            c.con_marco = true;
        }
        (!r.texto.starts_with("Lienzo destino: vacio")).then_some(r.texto)
    }

    /// Lo dibujado, al lienzo de la conversacion.
    fn al_lienzo_del_chat(&mut self, elementos: Vec<Value>) -> Result<String, String> {
        if elementos.is_empty() {
            return Err("no salio ninguna figura".into());
        }
        let documento = pindesk_ia::lienzo::documento(elementos);
        // Que lo lea el lienzo de verdad antes de tocar nada.
        pindesk_motor2d::excalidraw::leer(&documento).map_err(|_| "el lienzo no pudo leer las figuras".to_string())?;
        let c = self.chat.as_mut().ok_or("aqui no hay lienzo")?;
        c.ultimo_dibujo = Some(documento.clone());
        let marco = c.con_marco.then_some(c.ctx.marco);
        let (r, referencia) = super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &super::al_lienzo::Trabajo::Dibujar(documento), marco)?;
        c.apuntar(&r.ids, referencia);
        Ok(r.texto)
    }

    /// **Una foto o una pagina de PDF al lienzo del chat** (`hoja_a_lienzo`):
    /// leerla, pasarla zona a zona y meterla en un paso, con sus fotos.
    fn hoja_a_lienzo(&mut self, args: &Value) -> Result<String, String> {
        use super::hoja_a_lienzo as h;
        let c = self.chat.as_ref().ok_or("aqui no hay lienzo")?;
        let vision = motor_de_vision(&c.nucleo).ok_or(pindesk_ia::hoja::SOLO_NUBE)?;
        let app = self.app.clone().ok_or("aqui no se pueden leer adjuntos")?;
        let pedido = pindesk_ia::hoja::Pedido::de(args);
        let validos: Vec<AdjuntoIa> = self
            .adjuntos
            .iter()
            .filter(|a| es_imagen(&a.ruta) || a.ruta.to_lowercase().ends_with(".pdf"))
            .cloned()
            .collect();
        if validos.is_empty() {
            return Err("no hay ninguna foto ni PDF adjunto que pasar al lienzo".into());
        }
        let a = match pedido.archivo.as_deref() {
            Some(n) => {
                let n = pindesk_ia::acciones::normalizar(n);
                validos.iter().find(|a| pindesk_ia::acciones::normalizar(&a.nombre).contains(&n)).unwrap_or(&validos[validos.len() - 1])
            }
            None => &validos[validos.len() - 1],
        };
        let pagina = h::leer(app.as_ref(), Path::new(&a.ruta), pedido.pagina)?;
        let mut o = pindesk_ia::hoja::Opciones::default();
        if let Some(w) = pedido.ancho {
            o.ancho = w;
        }
        self.semilla += 1;
        let pintor = |hechos: &[pindesk_ia::hoja::montaje::Hecho], tam: (f32, f32), ancho: u32| h::pintar(app.as_ref(), hechos, tam, ancho);
        let pasada = h::pasar(&pagina, Some(vision.as_ref()), Some(&pintor), &o, pedido.fiel, self.semilla, &|| false, &mut |_, _| {})?;
        let (documento, imagenes) = h::documento_de(&pasada.hechos)?;
        let c = self.chat.as_mut().ok_or("aqui no hay lienzo")?;
        let marco = c.con_marco.then_some(c.ctx.marco);
        let trabajo = super::al_lienzo::Trabajo::DibujarHoja { documento: documento.clone(), imagenes };
        let (r, referencia) = super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &trabajo, marco)?;
        c.ultimo_dibujo = Some(documento);
        c.apuntar(&r.ids, referencia);
        Ok(format!("{} — {}", h::contar(&pasada), r.texto))
    }

    /// **Editar lo que ya hay** (`pindesk_ia::edicion`).
    fn editar(&mut self, e: &pindesk_ia::edicion::Edicion) -> Result<String, String> {
        if self.chat.as_ref().is_some_and(|c| !c.con_marco) {
            // Sin resumen al empezar: se pregunta ahora, para medir desde
            // el mismo sitio.
            let _ = self.resumen_del_lienzo();
        }
        let c = self.chat.as_mut().ok_or("aqui no hay lienzo que editar")?;
        let trabajo = super::al_lienzo::Trabajo::Editar {
            edicion: Box::new(e.clone()),
            ctx: c.ctx.clone(),
        };
        let (r, referencia) = super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &trabajo, None)?;
        c.apuntar(&r.ids, referencia);
        Ok(r.texto)
    }

    /// **La biblioteca de figuras**, la misma del panel del lienzo.
    fn figuras(&mut self, p: &pindesk_ia::figuras::PedidoFiguras) -> Result<String, String> {
        use pindesk_ia::figuras::{PedidoFiguras, buscar, lista};
        use pindesk_motor2d::biblioteca;
        let nucleo = self.chat.as_ref().map(|c| c.nucleo.clone()).ok_or("aqui no hay lienzo")?;
        let todas = nucleo.biblioteca_cargar().map_err(|e| format!("no se pudo leer la biblioteca de figuras: {e}"))?;
        match p {
            PedidoFiguras::Lista => Ok(lista(&todas)),
            // La rehace quien tiene el lienzo: el abierto (con lo elegido)
            // o, cerrado, el del chat en su fichero.
            PedidoFiguras::Alargar { nombre, intervalo } => {
                let trabajo = super::al_lienzo::Trabajo::Plantilla {
                    nombre: nombre.clone(),
                    intervalo: intervalo.clone(),
                };
                let c = self.chat.as_mut().ok_or("aqui no hay lienzo")?;
                let (r, referencia) = super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &trabajo, None)?;
                c.apuntar(&r.ids, referencia);
                Ok(r.texto)
            }
            // Las secciones de la plantilla, para leerlas antes de cambiarlas:
            // por su nombre sin mirar el lienzo; si no, la que hay en el.
            PedidoFiguras::Secciones { nombre: Some(n) } => pindesk_ia::figuras::secciones_de_nombre(n),
            PedidoFiguras::Secciones { nombre: None } => {
                let c = self.chat.as_ref().ok_or("aqui no hay lienzo")?;
                let trabajo = super::al_lienzo::Trabajo::Secciones;
                super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &trabajo, None).map(|(r, _)| r.texto)
            }
            PedidoFiguras::Poner { nombre } => {
                let f = buscar(&todas, nombre).ok_or_else(|| format!("no hay ninguna figura guardada como «{nombre}» ({})", lista(&todas)))?;
                self.semilla += 1;
                let els = pindesk_ia::lienzo::elementos_de_figura(f, (0.0, 0.0), self.semilla);
                let r = self.al_lienzo_del_chat(els)?;
                Ok(format!("{r}: la figura «{}»", f.nombre))
            }
            PedidoFiguras::Guardar { nombre } => {
                let (piezas, de_donde) = self.lo_que_guardar()?;
                let figura = biblioteca::FiguraGuardada {
                    id: biblioteca::id_nuevo(),
                    nombre: nombre.clone(),
                    elementos: biblioteca::normalizar(&piezas),
                };
                if !nucleo.biblioteca_anadir(figura).unwrap_or(false) {
                    return Err("no se pudo escribir la biblioteca de figuras".into());
                }
                Ok(format!(
                    "guardada la figura «{nombre}» ({} piezas, {de_donde}); esta en el menu de figuras del lienzo",
                    piezas.len()
                ))
            }
        }
    }

    /// Lo elegido en el lienzo abierto; si no hay nada elegido, lo ultimo
    /// que dibujo el asistente en este turno.
    fn lo_que_guardar(&self) -> Result<(Vec<pindesk_motor2d::Elemento>, &'static str), String> {
        let c = self.chat.as_ref().ok_or("aqui no hay lienzo")?;
        if let Ok((r, _)) = super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &super::al_lienzo::Trabajo::Elegido, None)
            && !r.elegido.is_empty()
        {
            return Ok((r.elegido, "lo elegido en el lienzo"));
        }
        let ultimo = c
            .ultimo_dibujo
            .as_deref()
            .ok_or("no hay nada elegido en el lienzo ni nada dibujado antes: elige lo que quieres guardar")?;
        Ok((super::al_lienzo::elementos_de(ultimo)?, "lo ultimo que dibuje"))
    }

    pub(crate) fn en_la_nube(mut self, nube: bool) -> EjecutorDelMac {
        self.nube = nube;
        self
    }

    /// **Busca en los documentos del usuario.** Con la nube, solo si lo
    /// permite (se pregunta la primera vez).
    fn buscar(&mut self, p: &pindesk_ia::documentos::PeticionBusqueda) -> Result<String, String> {
        let nucleo = self.nucleo.clone().ok_or("aqui no hay documentos en los que buscar")?;
        if self.nube {
            let app = self.app.clone();
            let confirmar = |q: &str| app.as_ref().is_some_and(|x| x.confirmar(q.to_string()));
            if !documentos::permiso_nube(Some(&nucleo), &confirmar) {
                return Err(documentos::SIN_PERMISO_NUBE.into());
            }
        }
        let raiz = nucleo.ruta().to_path_buf();
        let lector = LectorDelMac {
            raiz: raiz.clone(),
            app: self.app.clone(),
        };
        let (hallazgos, aviso) = documentos::buscar(&raiz, p, &lector);
        Ok(self.citas.anadir(&p.consulta, hallazgos, aviso.as_deref()))
    }

    pub(crate) fn con_app(mut self, app: Arc<dyn AppIa>) -> EjecutorDelMac {
        self.app = Some(app);
        self
    }

    pub(crate) fn con_nucleo(mut self, nucleo: Option<Arc<Nucleo>>) -> EjecutorDelMac {
        self.nucleo = nucleo;
        self
    }

    /// Lo dibujado en el turno, como un `.excalidraw` entero.
    pub(crate) fn lienzo(&mut self) -> Option<String> {
        (!self.elementos.is_empty()).then(|| pindesk_ia::lienzo::documento(std::mem::take(&mut self.elementos)))
    }

    /// Donde empieza lo siguiente: debajo de lo de antes, para no pisarse.
    fn origen(&self) -> (f64, f64) {
        if self.elementos.is_empty() {
            return (0.0, 0.0);
        }
        let abajo = self
            .elementos
            .iter()
            .filter_map(|e| Some(e["y"].as_f64()? + e["height"].as_f64().unwrap_or(0.0)))
            .fold(0.0_f64, f64::max);
        (0.0, abajo + 40.0)
    }

    fn poner(&mut self, nuevos: Vec<Value>) -> String {
        let n = nuevos.len();
        self.elementos.extend(nuevos);
        format!("dibujadas {n} figuras")
    }

    /// El adjunto que se pide: por nombre (sin mayusculas, vale un trozo) o,
    /// sin nombre, el ultimo (Windows, `ocr::elegir`).
    fn elegir(&self, nombre: Option<&str>, solo_imagenes: bool) -> Result<&AdjuntoIa, String> {
        let lista: Vec<&AdjuntoIa> = self.adjuntos.iter().filter(|a| !solo_imagenes || es_imagen(&a.ruta)).collect();
        let Some(ultimo) = lista.last() else {
            return Err(if solo_imagenes {
                "no hay ninguna imagen adjunta; pide al usuario que adjunte la foto".into()
            } else {
                "no hay ningun PDF ni imagen adjunto en esta conversacion; pide al usuario que lo adjunte".into()
            });
        };
        let Some(nombre) = nombre.map(str::trim).filter(|n| !n.is_empty()) else {
            return Ok(ultimo);
        };
        let buscado = nombre.to_lowercase();
        lista
            .iter()
            .rev()
            .find(|a| a.nombre.to_lowercase() == buscado)
            .or_else(|| lista.iter().rev().find(|a| a.nombre.to_lowercase().contains(&buscado)))
            .copied()
            // Un nombre que no esta no es motivo para no calcar (Windows).
            .or(if solo_imagenes { Some(*ultimo) } else { None })
            .ok_or_else(|| {
                let hay: Vec<&str> = lista.iter().map(|a| a.nombre.as_str()).collect();
                format!("no hay ningun adjunto llamado «{nombre}»; hay: {}", hay.join(", "))
            })
    }

    fn calcar(&mut self, p: &pindesk_ia::calcar::Parametros) -> Result<String, String> {
        let ruta = PathBuf::from(&self.elegir(p.imagen.as_deref(), true)?.ruta);
        let img = pindesk_codec::imagen::cargar(&ruta).map_err(|e| format!("no se pudo abrir la imagen: {e}"))?;
        let c = pindesk_ia::calcar::calcar(&img.pixeles, img.ancho, img.alto, p);
        self.semilla += 1;
        let els = pindesk_ia::lienzo::elementos_de_calcado(&c, self.origen(), self.semilla);
        if els.is_empty() {
            return Err("la imagen no tiene formas que calcar (esta en blanco o casi)".into());
        }
        if self.chat.is_some() {
            return self.al_lienzo_del_chat(els);
        }
        Ok(self.poner(els))
    }

    /// El adjunto pedido y su texto entero.
    fn leer_entero(&self, p: &pindesk_ia::herramientas::PeticionOcr) -> Result<(AdjuntoIa, String), String> {
        let a = self.elegir(p.archivo.as_deref(), false)?;
        let app = self.app.as_ref().ok_or("aqui no se pueden leer adjuntos")?;
        let paginas = p.paginas.iter().map(|&(desde, hasta)| RangoPaginas { desde, hasta }).collect();
        let texto = app.leer_texto(a.ruta.clone(), paginas).map_err(|e| e.to_string())?;
        if texto.trim().is_empty() {
            return Err(format!("{} no tiene texto que se pueda leer", a.nombre));
        }
        Ok((a.clone(), texto))
    }

    /// Lo leido, recortado para el modelo; en una conversacion el texto
    /// entero queda ademas en el chat (nota y `.txt`).
    fn leer(&mut self, p: &pindesk_ia::herramientas::PeticionOcr) -> Result<String, String> {
        let (a, texto) = self.leer_entero(p)?;
        let para_el_modelo = recortar(&texto, LEIDO_PARA_EL_MODELO);
        if let Some(c) = self.chat.as_mut() {
            c.leidos.push((a, texto));
        }
        Ok(para_el_modelo)
    }

    fn accion(&self, a: &AccionApp) -> Result<String, String> {
        if pindesk_ia::web::es_de_la_web(a.herramienta) {
            return web_del_mac(a);
        }
        let de_conexiones = pindesk_ia::conexiones::acciones::es_de_conexiones(a.herramienta);
        if pindesk_ia::acciones_documentos::es_de_documentos(a.herramienta) || de_conexiones {
            let n = self.nucleo.as_ref().ok_or("aqui no se pueden abrir documentos")?;
            let proyecto = self.chat.as_ref().map(|c| c.chat.clone()).unwrap_or_default();
            let cx = super::documentos_acciones::Contexto {
                nucleo: n,
                proyecto: &proyecto,
                adjuntos: &self.adjuntos,
                app: self.app.as_deref(),
                parar: &|| false,
                desfase_ms: self.desfase_ms,
            };
            if de_conexiones {
                return super::conexiones::hacer(a, &cx);
            }
            return super::documentos_acciones::hacer(a, &cx);
        }
        let app = self.app.clone();
        let confirmar = |q: &str| app.as_ref().is_some_and(|x| x.confirmar(q.to_string()));
        let mut mandar = |p: &Value| -> Result<(), String> {
            match app.as_ref() {
                Some(x) => x.pedido(p.to_string()).map_or(Ok(()), Err),
                None => Err("aqui no se pueden hacer acciones de la app".into()),
            }
        };
        let ahora = Momento::de_ms_locales(crate::ahora_ms() + self.desfase_ms);
        // «nota_en_chat» (Windows `la_app/chats.rs`, a6992fea): lo que
        // guarda el agente, como una nota en un chat.
        if a.herramienta == pindesk_ia::la_app::NOTA_EN_CHAT
            && let Some(n) = &self.nucleo
        {
            let fuente = FuenteDelMac { nucleo: n.clone(), desfase_ms: self.desfase_ms, ahora };
            let raiz = n.ruta().to_path_buf();
            let textos = crate::textos::textos_de_la_app(raiz.to_string_lossy().into_owned(), String::new());
            let pregunta = |chat: &str| {
                textos.con_argumentos(
                    "agente-preg-mandar-compartido".into(),
                    std::iter::once(("chat".to_string(), chat.to_string())).collect(),
                )
            };
            let abierto = self.chat.as_ref().map(|c| c.chat.clone());
            return super::nota_en_chat::hacer(&a.pedido, &raiz, &fuente, abierto.as_deref(), &pregunta, &confirmar, &mut mandar);
        }
        // Las demas de los chats (crear, renombrar, borrar, reenviar, mover,
        // fijar, copiar y borrar mensajes), como Windows `la_app/chats.rs`.
        if super::chats_del_agente::es_suya(a.herramienta)
            && let Some(n) = &self.nucleo
        {
            let fuente = FuenteDelMac { nucleo: n.clone(), desfase_ms: self.desfase_ms, ahora };
            let textos = crate::textos::textos_de_la_app(n.ruta().to_string_lossy().into_owned(), String::new());
            let texto = |k: &str, args: &[(&str, String)]| {
                textos.con_argumentos(k.into(), args.iter().map(|(a, b)| (a.to_string(), b.clone())).collect())
            };
            let abierto = self.chat.as_ref().map(|c| c.chat.clone());
            let mut cx = super::chats_del_agente::Contexto {
                nucleo: n,
                fuente: &fuente,
                abierto: abierto.as_deref(),
                texto: &texto,
                confirmar: &confirmar,
                mandar: &mut mandar,
            };
            return super::chats_del_agente::hacer(a.herramienta, &a.pedido, &mut cx);
        }
        match &self.nucleo {
            Some(n) => {
                let fuente = FuenteDelMac {
                    nucleo: n.clone(),
                    desfase_ms: self.desfase_ms,
                    ahora,
                };
                pindesk_ia::tareas::hacer(a, &fuente, &confirmar, &mut mandar)
            }
            None if a.es_consulta() || !a.por_resolver.is_empty() => Err("no puedo leer las listas de tareas desde aqui".into()),
            None => {
                let fijas = Fijas {
                    ahora: Some(ahora),
                    ..Default::default()
                };
                pindesk_ia::tareas::hacer(a, &fijas, &confirmar, &mut mandar)
            }
        }
    }
}

impl Ejecutor for EjecutorDelMac {
    fn ejecutar(&mut self, llamada: &Llamada) -> Result<String, String> {
        // `crear_figura_svg` (Windows 9a18caad, Android b27d4f3b): como
        // `dibujar_svg` y, con `guardar_como`, tambien a «Mías», la
        // biblioteca de las figuras (la que viaja).
        if let Llamada::Svg(s) = llamada
            && let Some(f) = &s.figura
            && let Some(nombre) = f.guardar_como.clone()
        {
            let dibujado = self.ejecutar(&Llamada::Svg(pindesk_ia::svg::Svg { figura: None, ..s.clone() }))?;
            let guardado = match (&self.nucleo, pindesk_ia::svg::figura_de_svg(&f.svg, &nombre)) {
                (Some(n), Ok(mut figura)) => {
                    figura.nombre = nombre.clone();
                    match n.biblioteca_anadir(figura) {
                        Ok(true) => format!("Guardada tambien en «Mias» como «{nombre}»."),
                        _ => "No se pudo guardar en «Mias»: no se pudo escribir la biblioteca de figuras.".into(),
                    }
                }
                (_, Err(e)) => format!("No se pudo guardar en «Mias»: {e}"),
                (None, _) => "No se pudo guardar en «Mias» desde aqui.".into(),
            };
            return Ok(format!("{dibujado}\n{guardado}"));
        }
        match llamada {
            l if l.dibuja() => {
                self.semilla += 1;
                if self.chat.is_some() {
                    let nuevos = pindesk_ia::lienzo::elementos(l, (0.0, 0.0), self.semilla);
                    return self.al_lienzo_del_chat(nuevos);
                }
                let nuevos = pindesk_ia::lienzo::elementos(l, self.origen(), self.semilla);
                Ok(self.poner(nuevos))
            }
            // Preguntar al plano (Windows 2478716e): un DWG/DXF del chat.
            Llamada::Artefacto(pindesk_artefactos::Pedido::AlPlano(p)) => {
                let raiz = self.nucleo.as_ref().map(|n| n.ruta().to_path_buf());
                let chat = self.chat.as_ref().map(|c| c.chat.clone());
                match raiz {
                    Some(r) => super::planos::hacer(p, &r, chat.as_deref()),
                    None => Err("aqui no hay un chat con planos".into()),
                }
            }
            Llamada::Calcar(p) => self.calcar(p),
            Llamada::Ocr(p) => self.leer(p),
            Llamada::Editar(e) if self.chat.is_some() => self.editar(e),
            Llamada::Figuras(p) if self.chat.is_some() => self.figuras(p),
            Llamada::Ayuda(pregunta) => Ok(pindesk_ia::conocimiento::responder(pregunta)),
            Llamada::Buscar(p) => self.buscar(p),
            Llamada::App(a) if a.herramienta == pindesk_ia::hoja::NOMBRE && self.chat.is_some() => self.hoja_a_lienzo(&a.pedido),
            Llamada::App(a) if pindesk_ia::acciones::es_de_lienzos(a.herramienta) && self.chat.is_some() => self.lienzos(a),
            // El navegador del agente (Windows 3fc1764e): lo delicado se pregunta.
            Llamada::App(a) if pindesk_ia::navegar::es_de_navegar(a.herramienta) => {
                let app = self.app.clone();
                let confirmar = |q: &str| app.as_ref().is_some_and(|x| x.confirmar(q.to_string()));
                crate::navegar::hacer(a, &confirmar, self.desfase_ms)
            }
            Llamada::App(a) if el_mac_lo_hace(a.herramienta, self.chat.is_some()) => self.accion(a),
            otra => Err(format!("{} aun no se puede hacer en PinDesk para Mac", otra.nombre())),
        }
    }

    /// **Mirar el lienzo** (`ojos`): quien tiene la escena copia la zona y
    /// Swift la pinta con el pintor del lienzo.
    fn ver(&mut self, m: &pindesk_ia::ojos::Mirada) -> Result<pindesk_ia::ojos::Vista, String> {
        if m.zona == pindesk_ia::ojos::Zona::Documento {
            return Err("ver un documento anotado aun no se puede en PinDesk para Mac".into());
        }
        if self.chat.as_ref().is_some_and(|c| !c.con_marco) {
            // Que la rejilla mida desde donde mide el resumen.
            let _ = self.resumen_del_lienzo();
        }
        let c = self.chat.as_ref().ok_or("aqui no hay lienzo que mirar")?;
        let app = self.app.clone().ok_or("aqui no se puede pintar la vista")?;
        let mut ctx = c.ctx.clone();
        if m.zona == pindesk_ia::ojos::Zona::Turno {
            ctx.ultimos = c.del_turno.clone();
        }
        let t0 = std::time::Instant::now();
        let trabajo = super::al_lienzo::Trabajo::Ver { mirada: m.clone(), ctx: ctx.clone() };
        let (r, _) = super::al_lienzo::en_el_chat(&c.nucleo, &c.chat, c.destino.as_deref(), &trabajo, None)?;
        let enc = r.vista.ok_or("el lienzo no devolvio nada que ver")?;
        let para = super::ojos::para_pintar(*enc);
        let png = app.pintar_vista(para.clone()).ok_or("no se pudo pintar la vista del lienzo")?;
        Ok(super::ojos::vista(&para, ctx.marco, m.marcas, png, t0.elapsed().as_millis()))
    }

    fn puede_preguntar(&self) -> bool {
        self.preguntar.is_some()
    }

    fn preguntar(&mut self, p: &pindesk_ia::preguntar::Pregunta) -> pindesk_ia::preguntar::Contestada {
        match &self.preguntar {
            Some(f) => f(p),
            None => pindesk_ia::preguntar::Contestada::SinRespuesta,
        }
    }

    /// Una copia del lienzo antes de cada ronda de correccion.
    fn guardar_version(&mut self) -> Option<usize> {
        let copia = self.trabajo_en_el_lienzo(super::al_lienzo::Trabajo::Copia).ok()?.copia?;
        self.versiones.push(copia);
        Some(self.versiones.len() - 1)
    }

    /// La correccion lo dejo peor: vuelve a la copia, como un paso mas.
    fn volver_a_version(&mut self, version: usize) -> Result<(), String> {
        let copia = self.versiones.get(version).cloned().ok_or("esa version no se guardo")?;
        self.trabajo_en_el_lienzo(super::al_lienzo::Trabajo::VolverA { copia }).map(|_| ())
    }

    /// Lo que se mide sin modelo (`pindesk_ia::lint`) en todo el lienzo.
    fn comprobar(&mut self) -> Option<Vec<String>> {
        let r = self.trabajo_en_el_lienzo(super::al_lienzo::Trabajo::Comprobar).ok()?;
        Some(r.texto.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
    }

    /// Lo que dibuja antes que lo que edita (`edicion::en_orden`).
    fn ejecutar_varias(&mut self, llamadas: &[Llamada]) -> Vec<Result<String, String>> {
        pindesk_ia::edicion::en_orden(llamadas, |l| self.ejecutar(l))
    }
}

/// Pega la vista del lienzo al pedido del usuario (la imagen delante, como
/// una foto adjunta, y su leyenda detras del texto).
fn poner_vista(historial: &mut [Mensaje], v: &pindesk_ia::ojos::Vista) {
    use pindesk_ia::motor::{Parte, Rol};
    let Some(m) = historial.iter_mut().rev().find(|m| m.rol == Rol::Usuario) else { return };
    m.partes.insert(0, Parte::Imagen { bytes: v.png.clone(), mime: "image/png".into() });
    m.partes.push(Parte::Texto(format!(
        "\n\n(La imagen adjunta es la vista del lienzo ahora; {})",
        v.texto.trim_start_matches(pindesk_ia::ojos::MARCA).trim()
    )));
}

/// Cuantas cosas hay en un lienzo (su fichero), para `lienzos_del_chat`.
fn cuantas_cosas(ruta: &Path) -> Option<usize> {
    let texto = std::fs::read_to_string(ruta).ok()?;
    let lienzo = pindesk_motor2d::excalidraw::leer(&texto).ok()?;
    Some(pindesk_motor2d::excalidraw::a_escena(&lienzo).cuantos_visibles())
}

/// Recorta a `n` letras diciendolo.
fn recortar(texto: &str, n: usize) -> String {
    if texto.chars().count() <= n {
        return texto.to_string();
    }
    let mut s: String = texto.chars().take(n).collect();
    s.push_str("\n[…recortado]");
    s
}

/// **Las tareas del usuario, para el asistente**: las listas de todos los
/// chats como las ve la ventana de Tareas (`Nucleo::tareas`) y los chats.
pub(crate) struct FuenteDelMac {
    pub(crate) nucleo: Arc<Nucleo>,
    pub(crate) desfase_ms: i64,
    pub(crate) ahora: Momento,
}

impl FuenteTareas for FuenteDelMac {
    fn listas(&self) -> Vec<VistaLista> {
        let Ok(listas) = self.nucleo.tareas(self.desfase_ms) else { return Vec::new() };
        listas
            .into_iter()
            .map(|l| VistaLista {
                proyecto: l.chat,
                chat: l.nombre_chat,
                guardados: l.guardados,
                codigo: l.mensaje,
                titulo: l.titulo,
                cuando: l.cuando,
                tareas: l
                    .tareas
                    .into_iter()
                    .map(|t| VistaTarea {
                        indice: t.indice as usize,
                        texto: t.texto.trim().to_string(),
                        hecha: t.hecha,
                        creada: t.creada.as_deref().and_then(dia_de),
                        vence: t.recuerda.map(Momento::de_ms_locales),
                    })
                    .collect(),
            })
            .collect()
    }

    fn chats(&self) -> Vec<Chat> {
        pindesk_proyecto::almacen::Indice::leer_si_esta(self.nucleo.ruta())
            .map(|i| {
                i.proyectos
                    .iter()
                    .map(|f| Chat {
                        id: f.id.clone(),
                        nombre: f.nombre.clone(),
                        guardados: f.es_guardados(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn ahora(&self) -> Momento {
        self.ahora
    }
}

/// `AAAA-MM-DD` en dias desde 1970.
fn dia_de(s: &str) -> Option<i64> {
    let mut p = s.trim().splitn(3, '-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    fechas::existe(y, m, d).then(|| fechas::dias_de(y, m, d))
}

#[cfg(test)]
mod pruebas;

/// **Una herramienta de la app pedida desde fuera** (el MCP: Claude Desktop,
/// Claude Code; el pedido `herramienta` de Windows). La misma fila de la
/// tabla y el mismo camino que el asistente: se valida, se pregunta lo que
/// borra (con `app.confirmar`) y se hace. Devuelve lo que se le dice al
/// cliente. Bloquea: Swift lo llama fuera del hilo principal.
#[uniffi::export]
pub fn ia_hacer_herramienta(
    nucleo: Arc<Nucleo>,
    nombre: String,
    args_json: String,
    desfase_ms: i64,
    app: Arc<dyn AppIa>,
) -> Result<String, ErrorNucleo> {
    let mal = |detalle: String| ErrorNucleo::Asistente { detalle };
    let fila = pindesk_ia::acciones::por_nombre(&nombre).ok_or_else(|| mal(format!("herramienta desconocida: {nombre}")))?;
    let args: serde_json::Map<String, Value> = match serde_json::from_str::<Value>(&args_json) {
        Ok(Value::Object(m)) => m,
        Ok(Value::Null) | Err(_) if args_json.trim().is_empty() => serde_json::Map::new(),
        _ => return Err(mal("los argumentos no son un objeto JSON".into())),
    };
    let accion = pindesk_ia::acciones::validar(fila, &args).map_err(|e| mal(e.to_string()))?;
    let ej = EjecutorDelMac::nuevo(Vec::new(), desfase_ms).con_app(app).con_nucleo(Some(nucleo));
    ej.accion(&accion).map_err(mal)
}
