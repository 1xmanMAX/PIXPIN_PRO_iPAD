//! **El estilo de color «Aurora»** (Android 0.220, `ui/theme/Aurora.kt`,
//! 13-nov-2026): un juego de colores entero, de dia y de noche, al lado del
//! de siempre (Clasico, con su Cosmos), que no cambia ni un pixel.
//!
//! El usuario, en el movil: «los colores todo negros hacen que algunas cosas
//! no se vean o no se distingan; que los colores esten bien disenados y
//! combinados y que toda la app siga ese diseno; pero sin quitar los otros
//! estilos». Se elige en Ajustes › Apariencia › Estilo de color y sigue el
//! dia o la noche de Windows (el mismo `tema_claro` que el resto).
//!
//! # Como estan hechos
//!
//! Los colores son **los del movil, tal cual** (`AuroraDia`, `AuroraNoche`,
//! `PinDeskColoresDia` y `PinDeskColoresNoche`), pasados de `Color(0xFFrrggbb)`
//! a `0xrrggbb`. Alli salen de paletas tonales de Material 3 por L* (tinte
//! 192 el primario verde azulado, 245 el secundario pizarra, 318 el terciario
//! violeta; neutros frios de tinte 235):
//!
//! - **Noche sin negro**: el papel a tono 10 (`#141D21`) y los contenedores
//!   subiendo de 5 en 5 de L*, para que tarjeta, barra y menu se despeguen.
//! - **Dia sin deslumbrar**: el papel a tono 96,5 (`#EFF6FA`); lo blanco,
//!   para lo que va encima.
//! - Todo texto sobre su fondo pasa de **4,5:1** y todo icono o borde de
//!   **3:1** (lo comprueban las pruebas de abajo, con la formula de WCAG).
//!
//! Este modulo es **solo datos y cuentas**: el esquema de Material
//! ([`Esquema`]), los colores propios de PinDesk ([`Colores`]: chat, visores,
//! pildora, estados) y si esta puesto ([`fijar`], [`activo`], [`actual`]).
//! Cada ventana los lee de aqui: con el estilo de siempre [`actual`] da
//! `None` y cada sitio sigue con sus colores de antes.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// El esquema de Material 3 del movil, con los mismos nombres (en
/// `snake_case`). Cada color es `0xRRGGBB`, opaco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Esquema {
    pub primary: u32,
    pub on_primary: u32,
    pub primary_container: u32,
    pub on_primary_container: u32,
    pub inverse_primary: u32,
    pub secondary: u32,
    pub on_secondary: u32,
    pub secondary_container: u32,
    pub on_secondary_container: u32,
    pub tertiary: u32,
    pub on_tertiary: u32,
    pub tertiary_container: u32,
    pub on_tertiary_container: u32,
    pub error: u32,
    pub on_error: u32,
    pub error_container: u32,
    pub on_error_container: u32,
    pub background: u32,
    pub on_background: u32,
    pub surface: u32,
    pub on_surface: u32,
    pub surface_variant: u32,
    pub on_surface_variant: u32,
    pub surface_tint: u32,
    pub inverse_surface: u32,
    pub inverse_on_surface: u32,
    pub outline: u32,
    pub outline_variant: u32,
    pub scrim: u32,
    pub surface_bright: u32,
    pub surface_dim: u32,
    pub surface_container_lowest: u32,
    pub surface_container_low: u32,
    pub surface_container: u32,
    pub surface_container_high: u32,
    pub surface_container_highest: u32,
}

/// **Los colores de PinDesk que Material no tiene** (`PinDeskColores` del
/// movil): estados, lienzo, cromo de los visores, chat, pildora del agente y
/// el cristal de los mandos que flotan sobre un documento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colores {
    /// Bien hecho, guardado, conectado; con su tinta y su contenedor.
    pub exito: u32,
    pub sobre_exito: u32,
    pub exito_contenedor: u32,
    pub sobre_exito_contenedor: u32,
    /// Cuidado: falta algo, se acaba el espacio.
    pub aviso: u32,
    pub sobre_aviso: u32,
    pub aviso_contenedor: u32,
    pub sobre_aviso_contenedor: u32,
    /// Para saber: una pista, un estado neutro.
    pub info: u32,
    pub sobre_info: u32,
    pub info_contenedor: u32,
    pub sobre_info_contenedor: u32,
    /// El papel del lienzo de dibujo y el de los planos.
    pub lienzo: u32,
    pub plano_fondo: u32,
    /// El cromo de los visores (rieles, barras, fichas) y lo elegido en el.
    pub cromo: u32,
    pub cromo_tinta: u32,
    pub cromo_elegido: u32,
    pub cromo_tinta_elegida: u32,
    /// Las burbujas del chat: la mia, la de otra persona y la del asistente,
    /// con su tinta y su hora.
    pub burbuja_mia: u32,
    pub tinta_mia: u32,
    pub hora_mia: u32,
    pub burbuja_ajena: u32,
    pub tinta_ajena: u32,
    pub hora_ajena: u32,
    pub burbuja_asistente: u32,
    pub tinta_asistente: u32,
    pub hora_asistente: u32,
    /// Los dos extremos del papel del chat (el degradado de detras).
    pub papel_chat_a: u32,
    pub papel_chat_b: u32,
    /// El fondo de lo seleccionado y el del resaltado (marcador, busqueda).
    pub seleccion: u32,
    pub resaltado: u32,
    /// Los enlaces sobre el papel.
    pub enlace: u32,
    /// El fondo de un bloque de codigo.
    pub fondo_codigo: u32,
    /// Las lineas que separan filas.
    pub separador: u32,
    /// El cristal de la pildora del agente (de arriba abajo) y su tinta.
    pub pildora_arriba: u32,
    pub pildora_abajo: u32,
    pub pildora_tinta: u32,
    /// El cristal **oscuro de dia y de noche** de los mandos que flotan
    /// encima de un documento, un plano o una foto (lo de debajo puede ser
    /// blanco o negro), con tinta blanca encima, y lo elegido en el. Se usa
    /// con el alfa que llevaba el de siempre ([`cristal_del_visor`]).
    pub cristal_visor: u32,
    pub cristal_visor_elegido: u32,
}

/// El juego entero de un momento del dia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aurora {
    pub noche: bool,
    pub esquema: Esquema,
    pub colores: Colores,
    /// El acento lleno de noche, el que lleva blanco encima: [`ACENTO_NOCHE`]
    /// en Aurora; con el color del tema, el suyo
    /// ([`crate::tema_de_semilla::acento_noche`]).
    pub acento_noche: u32,
}

pub const ESQUEMA_DIA: Esquema = Esquema {
    primary: 0x006561,
    on_primary: 0xFFFFFF,
    primary_container: 0xA7F0EB,
    on_primary_container: 0x00201F,
    inverse_primary: 0x3CDBD5,
    secondary: 0x295F79,
    on_secondary: 0xFFFFFF,
    secondary_container: 0xC2E8FF,
    on_secondary_container: 0x001E2C,
    tertiary: 0x744885,
    on_tertiary: 0xFFFFFF,
    tertiary_container: 0xF6D9FF,
    on_tertiary_container: 0x2F0740,
    error: 0xB12A2F,
    on_error: 0xFFFFFF,
    error_container: 0xFFDAD6,
    on_error_container: 0x3F0400,
    background: 0xEFF6FA,
    on_background: 0x182125,
    surface: 0xEFF6FA,
    on_surface: 0x182125,
    surface_variant: 0xCBE0EA,
    on_surface_variant: 0x3B4E57,
    surface_tint: 0x006561,
    inverse_surface: 0x2D363B,
    inverse_on_surface: 0xE7F3F8,
    outline: 0x5F737C,
    outline_variant: 0xAFC4CE,
    scrim: 0x000000,
    surface_bright: 0xF3FAFE,
    surface_dim: 0xD4DBDE,
    surface_container_lowest: 0xFFFFFF,
    surface_container_low: 0xE8EFF2,
    surface_container: 0xE1E8EB,
    surface_container_high: 0xDAE1E4,
    surface_container_highest: 0xD1D8DC,
};

pub const ESQUEMA_NOCHE: Esquema = Esquema {
    primary: 0x3CDBD5,
    on_primary: 0x003735,
    primary_container: 0x00504D,
    on_primary_container: 0xA1F1EC,
    inverse_primary: 0x006A67,
    secondary: 0x9BCDEB,
    on_secondary: 0x003548,
    secondary_container: 0x0D4C65,
    on_secondary_container: 0xC2E8FF,
    tertiary: 0xE7B5F9,
    on_tertiary: 0x471F58,
    tertiary_container: 0x5B3A68,
    on_tertiary_container: 0xF6D9FF,
    error: 0xFFB4AB,
    on_error: 0x68000F,
    error_container: 0x93001A,
    on_error_container: 0xFFDAD6,
    background: 0x141D21,
    on_background: 0xDEEAF0,
    surface: 0x141D21,
    on_surface: 0xDEEAF0,
    surface_variant: 0x34474F,
    on_surface_variant: 0xB5CAD4,
    surface_tint: 0x3CDBD5,
    inverse_surface: 0xD9E4EA,
    inverse_on_surface: 0x283236,
    outline: 0x8A9EA8,
    outline_variant: 0x495C65,
    scrim: 0x000000,
    surface_bright: 0x475256,
    surface_dim: 0x141D21,
    surface_container_lowest: 0x0A1519,
    surface_container_low: 0x1E272B,
    surface_container: 0x263034,
    surface_container_high: 0x313B3F,
    surface_container_highest: 0x3C464B,
};

pub const COLORES_DIA: Colores = Colores {
    exito: 0x19672D,
    sobre_exito: 0xFFFFFF,
    exito_contenedor: 0xC3EDC5,
    sobre_exito_contenedor: 0x002202,
    aviso: 0x7C5000,
    sobre_aviso: 0xFFFFFF,
    aviso_contenedor: 0xFFDDB6,
    sobre_aviso_contenedor: 0x271900,
    info: 0x006089,
    sobre_info: 0xFFFFFF,
    info_contenedor: 0xCAE6FF,
    sobre_info_contenedor: 0x001E2F,
    lienzo: 0xFCFCFC,
    plano_fondo: 0xFFFFFF,
    cromo: 0xE1E8EB,
    cromo_tinta: 0x3B4E57,
    cromo_elegido: 0xC2E8FF,
    cromo_tinta_elegida: 0x001E2C,
    burbuja_mia: 0xBDF9F5,
    tinta_mia: 0x071F1E,
    hora_mia: 0x005F5C,
    burbuja_ajena: 0xFFFFFF,
    tinta_ajena: 0x182125,
    hora_ajena: 0x4E616A,
    burbuja_asistente: 0xFBF0FF,
    tinta_asistente: 0x182125,
    hora_asistente: 0x70557A,
    papel_chat_a: 0x8CB9B6,
    papel_chat_b: 0x94B2C4,
    seleccion: 0x77D6D1,
    resaltado: 0xFBD7AD,
    enlace: 0x006089,
    fondo_codigo: 0xD6ECF6,
    separador: 0xC0D5DF,
    pildora_arriba: 0x2F4047,
    pildora_abajo: 0x173534,
    pildora_tinta: 0xE8EFF2,
    cristal_visor: 0x1E2A2F,
    cristal_visor_elegido: 0x006561,
};

pub const COLORES_NOCHE: Colores = Colores {
    exito: 0x8CD895,
    sobre_exito: 0x003912,
    exito_contenedor: 0x23502B,
    sobre_exito_contenedor: 0xC3EDC5,
    aviso: 0xFEB958,
    sobre_aviso: 0x442B00,
    aviso_contenedor: 0x5E4118,
    sobre_aviso_contenedor: 0xFFDDB6,
    info: 0x8BCEFF,
    sobre_info: 0x00344D,
    info_contenedor: 0x004C6D,
    sobre_info_contenedor: 0xCAE6FF,
    lienzo: 0x1B2326,
    plano_fondo: 0x171F22,
    cromo: 0x263034,
    cromo_tinta: 0xB5CAD4,
    cromo_elegido: 0x0D4C65,
    cromo_tinta_elegida: 0xC2E8FF,
    burbuja_mia: 0x095452,
    tinta_mia: 0xE0F1F0,
    hora_mia: 0x9CD0CD,
    burbuja_ajena: 0x3F4E54,
    tinta_ajena: 0xDEEAF0,
    hora_ajena: 0xAABFC9,
    burbuja_asistente: 0x55465A,
    tinta_asistente: 0xDEEAF0,
    hora_asistente: 0xCEBBD4,
    papel_chat_a: 0x11201F,
    papel_chat_b: 0x0F1B22,
    seleccion: 0x1B6966,
    resaltado: 0x78592F,
    enlace: 0x8BCEFF,
    fondo_codigo: 0x172A32,
    separador: 0x3B4E57,
    pildora_arriba: 0x394951,
    pildora_abajo: 0x1A3F3D,
    pildora_tinta: 0xE8EFF2,
    cristal_visor: 0x1E2A2F,
    cristal_visor_elegido: 0x006561,
};

pub const DIA: Aurora = Aurora {
    noche: false,
    esquema: ESQUEMA_DIA,
    colores: COLORES_DIA,
    acento_noche: ACENTO_NOCHE,
};

pub const NOCHE: Aurora = Aurora {
    noche: true,
    esquema: ESQUEMA_NOCHE,
    colores: COLORES_NOCHE,
    acento_noche: ACENTO_NOCHE,
};

/// **El acento lleno de noche** para lo que en el PC lleva tinta blanca
/// encima y a la vez se lee como texto sobre el papel (el boton de enviar
/// del chat, la pastilla elegida, el azul de los menus): el `primary` de
/// noche (`#3CDBD5`) con blanco encima da 1,6:1. Es el mismo tinte 192 a
/// tono 47 de L*: blanco encima 4,8:1 (AA para texto) y, como icono o letra
/// gruesa sobre el papel de noche, 3,6:1 (mas de 3:1). No esta en el movil:
/// alli lo lleno de noche lleva la tinta oscura del esquema.
pub const ACENTO_NOCHE: u32 = 0x00807B;

/// El juego de dia o el de noche.
pub const fn de(noche: bool) -> &'static Aurora {
    if noche { &NOCHE } else { &DIA }
}

/// **Las barras, menus y dialogos** que pinta la app con Aurora: el papel de
/// lo que flota (un contenedor por encima del papel), su filete, la tinta,
/// lo tenue, el velo de pasar el raton y el acento lleno que lleva blanco
/// encima (el boton puesto de una barra, lo elegido de un menu). Un sitio
/// para todas las ventanas que no tienen su propio juego (la barra de un pin,
/// el navegador, los menus sueltos).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColoresBarra {
    pub fondo: u32,
    pub borde: u32,
    pub tinta: u32,
    pub tenue: u32,
    /// El velo de pasar el raton (con alfa 0,08 de dia y 0,14 de noche).
    pub velo: u32,
    /// Lleno, con blanco encima.
    pub acento: u32,
}

/// Los de las barras, de dia o de noche.
pub const fn barra(a: &Aurora) -> ColoresBarra {
    let e = &a.esquema;
    ColoresBarra {
        fondo: if a.noche {
            e.surface_container
        } else {
            e.surface_container_lowest
        },
        borde: e.outline_variant,
        tinta: e.on_surface,
        tenue: e.on_surface_variant,
        velo: e.on_surface,
        acento: if a.noche { a.acento_noche } else { e.primary },
    }
}

/// **La barra o pildora del agente** con Aurora (Android `BarraDelAgente`:
/// su cristal sale de `pildora_arriba`/`pildora_abajo`, pizarra fria y verde
/// azulado hondo, con `pildora_tinta` encima). Va oscura de dia y de noche,
/// como en el movil, porque flota encima de cualquier cosa. Es de donde lo
/// leen la barra flotante del agente y su pildora: un sitio para todos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColoresAgente {
    /// El cristal: arriba (el fondo) y abajo (el degradado, el campo).
    pub fondo: u32,
    pub campo: u32,
    pub borde: u32,
    pub texto: u32,
    pub tenue: u32,
    /// El boton de enviar, lleno, con `texto` encima.
    pub acento: u32,
    /// El microfono grabando, lleno, con `texto` encima.
    pub grabando: u32,
    /// Lo seleccionado en el campo.
    pub seleccion: u32,
}

/// Los de la barra del agente, de dia o de noche.
pub const fn agente(a: &Aurora) -> ColoresAgente {
    let c = &a.colores;
    ColoresAgente {
        fondo: c.pildora_arriba,
        campo: c.pildora_abajo,
        borde: ESQUEMA_DIA.outline,
        texto: c.pildora_tinta,
        tenue: ESQUEMA_NOCHE.on_surface_variant,
        acento: c.cristal_visor_elegido,
        grabando: ESQUEMA_DIA.error,
        seleccion: COLORES_NOCHE.seleccion,
    }
}

// ------------------------------------------------------------- puesto o no

/// Lo pone quien lee los ajustes (al arrancar y al cambiarlos), como el tema
/// Cosmos: lo miran hilos que nacen aparte (el chat, los visores, la barra
/// del agente), y asi no hay que pasarlo por cada sitio que los abre.
static ACTIVO: AtomicBool = AtomicBool::new(false);

/// Pone o quita Aurora para toda la app.
pub fn fijar(activo: bool) {
    if ACTIVO.swap(activo, Ordering::Relaxed) != activo {
        avisar_cambio();
    }
}

/// **Cuantas veces ha cambiado el aspecto** (el estilo, el color del tema, el
/// dia o la noche de Ajustes, Cosmos): las ventanas abiertas guardan la que
/// vieron y, si ya no es esta, vuelven a sacar sus colores y se repintan
/// enteras. Asi un cambio en Ajustes se ve al momento, sin cerrar nada.
static VERSION: AtomicU64 = AtomicU64::new(0);

/// La version del aspecto de ahora (ver [`VERSION`]).
pub fn version() -> u64 {
    VERSION.load(Ordering::Relaxed)
}

/// **Algo del aspecto cambio** (lo llama quien lo cambia, tambien lo que no
/// es de aqui: el «Aspecto» de `pindesk_sistema::entorno`, Cosmos): sube la
/// version y olvida si era de dia o de noche, para que el siguiente
/// [`actual`] lo vuelva a mirar ya y no dentro de [`RELEER_MS`].
pub fn avisar_cambio() {
    NOCHE_VISTA.store(0, Ordering::Relaxed);
    VERSION.fetch_add(1, Ordering::Relaxed);
}

/// **El color del tema** (Android 0.242): la semilla puesta (con el bit 24
/// encendido; 0 sin color) y si de noche va en negro puro.
static SEMILLA: AtomicU32 = AtomicU32::new(0);
static NEGRO: AtomicBool = AtomicBool::new(false);
const CON_SEMILLA: u32 = 1 << 24;

/// **Pone el color del tema** para toda la app (`None`: sin color propio,
/// manda [`fijar`]). Con una semilla, Aurora va puesto con los colores de
/// esa semilla ([`crate::tema_de_semilla`]) aunque el estilo sea el de
/// siempre; `negro`: de noche, los fondos a `#000000`.
pub fn fijar_color(semilla: Option<u32>, negro: bool) {
    let antes = SEMILLA.swap(
        semilla.map_or(0, |s| (s & 0xFF_FFFF) | CON_SEMILLA),
        Ordering::Relaxed,
    );
    let negro_antes = NEGRO.swap(negro && semilla.is_some(), Ordering::Relaxed);
    if antes != SEMILLA.load(Ordering::Relaxed) || negro_antes != NEGRO.load(Ordering::Relaxed) {
        avisar_cambio();
    }
}

/// La semilla del color del tema puesta, si hay.
pub fn semilla() -> Option<u32> {
    let s = SEMILLA.load(Ordering::Relaxed);
    (s & CON_SEMILLA != 0).then_some(s & 0xFF_FFFF)
}

/// Si esta puesto Aurora (o un color del tema, que es Aurora de otro color).
pub fn activo() -> bool {
    ACTIVO.load(Ordering::Relaxed) || semilla().is_some()
}

/// **El juego de dia o de noche de ahora**: el del color del tema si hay uno
/// (calculado una vez por semilla y guardado), o el de Aurora.
pub fn juego(noche: bool) -> &'static Aurora {
    match semilla() {
        Some(s) => tenido(s, noche, NEGRO.load(Ordering::Relaxed) && noche),
        None => de(noche),
    }
}

/// Los juegos de las semillas ya calculados: pocos (uno por color elegido y
/// momento), y viven lo que la app.
fn tenido(semilla: u32, noche: bool, negro: bool) -> &'static Aurora {
    static HECHOS: Mutex<Vec<(u32, bool, bool, &'static Aurora)>> = Mutex::new(Vec::new());
    let mut v = HECHOS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, _, a)) = v
        .iter()
        .find(|(s, n, b, _)| *s == semilla && *n == noche && *b == negro)
    {
        return a;
    }
    let a: &'static Aurora = Box::leak(Box::new(crate::tema_de_semilla::juego(
        semilla, noche, negro,
    )));
    v.push((semilla, noche, negro, a));
    a
}

/// **Lo que una ventana saca de un juego** (su paleta, su tema del chat),
/// hecho una vez por juego y tipo y guardado lo que dura la app: las
/// ventanas piden su paleta en cada fotograma por `&'static`, y con el color
/// del tema el juego ya no es una constante.
pub fn derivado<T: Send + Sync + 'static>(
    a: &'static Aurora,
    hacer: impl FnOnce(&Aurora) -> T,
) -> &'static T {
    use std::any::{Any, TypeId};
    type Hecho = (TypeId, usize, &'static (dyn Any + Send + Sync));
    static HECHOS: Mutex<Vec<Hecho>> = Mutex::new(Vec::new());
    let clave = (TypeId::of::<T>(), a as *const Aurora as usize);
    let mut v = HECHOS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = v
        .iter()
        .find(|(t, p, _)| (*t, *p) == clave)
        .and_then(|(_, _, h)| h.downcast_ref::<T>())
    {
        return t;
    }
    let nuevo: &'static T = Box::leak(Box::new(hacer(a)));
    v.push((clave.0, clave.1, nuevo));
    nuevo
}

/// **El juego de ahora**, si esta puesto: el de dia o el de noche segun
/// Windows (`AppsUseLightTheme`). `None` con el estilo de siempre.
///
/// Se pide muchas veces por fotograma (cada color de Ajustes): el tema de
/// Windows se relee como mucho cada [`RELEER_MS`], no en cada llamada.
pub fn actual() -> Option<&'static Aurora> {
    activo().then(|| juego(noche_de_windows()))
}

/// Cada cuanto se vuelve a mirar si Windows va de dia o de noche.
pub const RELEER_MS: u64 = 1500;

/// 0 sin mirar todavia, 1 de dia, 2 de noche; y cuando se miro (ms desde
/// el primer vistazo).
static NOCHE_VISTA: AtomicU8 = AtomicU8::new(0);
static VISTA_MS: AtomicU64 = AtomicU64::new(0);

fn noche_de_windows() -> bool {
    static ORIGEN: OnceLock<Instant> = OnceLock::new();
    let ahora = ORIGEN.get_or_init(Instant::now).elapsed().as_millis() as u64;
    let vista = NOCHE_VISTA.load(Ordering::Relaxed);
    if vista != 0 && ahora.saturating_sub(VISTA_MS.load(Ordering::Relaxed)) < RELEER_MS {
        return vista == 2;
    }
    let noche = !pindesk_sistema::entorno::tema_claro();
    NOCHE_VISTA.store(if noche { 2 } else { 1 }, Ordering::Relaxed);
    VISTA_MS.store(ahora, Ordering::Relaxed);
    noche
}

/// El de dia o el de noche, si esta puesto, cuando quien pinta ya sabe si va
/// de noche (los visores, con su luna/sol propia).
pub fn con_noche(noche: bool) -> Option<&'static Aurora> {
    activo().then(|| juego(noche))
}

/// El cristal de los visores: el de Aurora, con el alfa de `de_siempre`, si
/// esta puesto; si no, `de_siempre` tal cual (`cristalDelVisor` del movil).
/// Los colores van como `(rgb, alfa)`.
pub fn cristal_del_visor(de_siempre: u32) -> u32 {
    if activo() {
        juego(false).colores.cristal_visor
    } else {
        de_siempre
    }
}

/// Lo elegido en el cristal de los visores (`elegidoDelVisor`).
pub fn elegido_del_visor(de_siempre: u32) -> u32 {
    if activo() {
        juego(false).colores.cristal_visor_elegido
    } else {
        de_siempre
    }
}

// ------------------------------------------------------------- maqueta

/// **Una pantalla en miniatura** (Android `MaquetaDelTema`, en Ajustes ›
/// Apariencia encima de las muestras del color): los pocos colores con que
/// se pinta, de dia o de noche, para ver el tema antes de quedarselo. La
/// barra de arriba con su titulo y un punto del acento, una ficha elegida y
/// otra con borde, una tarjeta con dos lineas, el boton principal y la barra
/// de abajo con lo elegido marcado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Maqueta {
    /// El papel de detras y su borde.
    pub fondo: u32,
    pub borde: u32,
    /// Las barras de arriba y de abajo.
    pub barra: u32,
    /// La tinta de los titulos y la tenue de lo demas.
    pub tinta: u32,
    pub tenue: u32,
    /// El acento lleno (el boton principal) y lo de encima.
    pub acento: u32,
    pub sobre_acento: u32,
    /// Lo elegido (una ficha, la pestana de abajo) y lo de encima.
    pub elegido: u32,
    pub sobre_elegido: u32,
    /// La tarjeta de en medio.
    pub tarjeta: u32,
}

/// La maqueta de un juego de Aurora o de un color del tema (los roles de
/// Material que usa la del movil).
pub const fn maqueta(a: &Aurora) -> Maqueta {
    let e = &a.esquema;
    Maqueta {
        fondo: e.background,
        borde: e.outline_variant,
        barra: e.surface_container,
        tinta: e.on_surface,
        tenue: e.on_surface_variant,
        acento: e.primary,
        sobre_acento: e.on_primary,
        elegido: e.secondary_container,
        sobre_elegido: e.on_secondary_container,
        tarjeta: e.surface_container_highest,
    }
}

/// **La del estilo de siempre** (Clasico, que no tiene esquema): los
/// colores del chat de siempre, los de Telegram de dia y de noche.
pub const fn maqueta_clasica(noche: bool) -> Maqueta {
    if noche {
        Maqueta {
            fondo: 0x17212B,
            borde: 0x2C3847,
            barra: 0x242F3D,
            tinta: 0xF5F5F5,
            tenue: 0x7F91A4,
            acento: 0x5288C1,
            sobre_acento: 0xFFFFFF,
            elegido: 0x2B5278,
            sobre_elegido: 0xFFFFFF,
            tarjeta: 0x243447,
        }
    } else {
        Maqueta {
            fondo: 0xFFFFFF,
            borde: 0xE0E0E0,
            barra: 0xF1F1F1,
            tinta: 0x222222,
            tenue: 0x707579,
            // El azul de Telegram un punto mas hondo: con blanco encima,
            // mas de 3:1 en la miniatura.
            acento: 0x168ACD,
            sobre_acento: 0xFFFFFF,
            elegido: 0x2A7FC0,
            sobre_elegido: 0xFFFFFF,
            tarjeta: 0xEFFFDE,
        }
    }
}

// ------------------------------------------------------------- paginas

/// `#rrggbb` de un color de Aurora.
fn css(c: u32) -> String {
    format!("#{c:06x}")
}

/// **Las variables de `nota.css`** (el lector de notas de WebView2,
/// `herramientas/lector-md`) con Aurora: el papel, la tinta, los grises
/// frios, las burbujas del chat y los acentos, de dia o de noche.
pub fn variables_nota(noche: bool) -> Vec<(&'static str, String)> {
    let a = juego(noche);
    let (e, c) = (&a.esquema, &a.colores);
    let v = |k: &'static str, x: u32| (k, css(x));
    if noche {
        vec![
            v("papel", e.surface),
            v("cabecera", e.surface_container_low),
            v("pastilla", e.surface_container_high),
            v("raya", e.surface_container_high),
            v("texto", e.on_surface),
            v("tenue", e.on_surface_variant),
            v("apagado", e.outline),
            v("menu", e.surface_container),
            v("elegido", e.surface_container_highest),
            v("boton-fondo", e.inverse_surface),
            v("boton-texto", e.inverse_on_surface),
            v("tabla-cabecera", e.surface_container_low),
            v("tabla-raya", c.separador),
            v("fondo-codigo", c.fondo_codigo),
            v("codigo", c.aviso),
            v("enlace", c.enlace),
            v("acento", e.primary),
            v("hecha", c.exito),
            v("formula", e.tertiary),
            v("barra-desliz", e.outline_variant),
            v("burbuja", c.burbuja_mia),
            v("burbuja-texto", c.tinta_mia),
            v("burbuja-hora", c.hora_mia),
        ]
    } else {
        vec![
            v("papel", e.surface),
            v("cabecera", e.surface_container),
            v("pastilla", e.surface_container_highest),
            v("raya", c.separador),
            v("texto", e.on_surface),
            v("tenue", e.on_surface_variant),
            v("apagado", e.outline),
            v("menu", e.surface_container_lowest),
            v("elegido", e.surface_container_high),
            v("boton-fondo", e.inverse_surface),
            v("boton-texto", e.inverse_on_surface),
            v("tabla-cabecera", e.surface_container),
            v("tabla-raya", c.separador),
            v("fondo-codigo", c.fondo_codigo),
            v("codigo", c.aviso),
            v("enlace", c.enlace),
            v("acento", e.primary),
            v("hecha", c.exito),
            v("formula", e.tertiary),
            v("barra-desliz", e.outline_variant),
            v("burbuja", c.burbuja_mia),
            v("burbuja-texto", c.tinta_mia),
            v("burbuja-hora", c.hora_mia),
        ]
    }
}

/// Las claves que tiene que llevar (las de `nota.css`), para las pruebas.
pub const VARIABLES_NOTA: [&str; 23] = [
    "papel",
    "cabecera",
    "pastilla",
    "raya",
    "texto",
    "tenue",
    "apagado",
    "menu",
    "elegido",
    "boton-fondo",
    "boton-texto",
    "tabla-cabecera",
    "tabla-raya",
    "fondo-codigo",
    "codigo",
    "enlace",
    "acento",
    "hecha",
    "formula",
    "barra-desliz",
    "burbuja",
    "burbuja-texto",
    "burbuja-hora",
];

/// La hoja de Aurora del lector de notas: como `nota.css` (la noche de
/// fabrica y el dia con `prefers-color-scheme: light`), con mas peso
/// (`:root:root`) para ganar este donde este en la pagina.
pub fn hoja_nota() -> String {
    let vars = |noche: bool| {
        variables_nota(noche)
            .into_iter()
            .map(|(k, v)| format!("--{k}:{v}"))
            .collect::<Vec<_>>()
            .join(";")
    };
    format!(
        ":root:root{{{}}}@media (prefers-color-scheme: light){{:root:root{{{}}}}}",
        vars(true),
        vars(false)
    )
}

// ------------------------------------------------------------- contraste

/// La luminancia relativa de WCAG 2.x de `0xRRGGBB`.
pub fn luminancia(rgb: u32) -> f64 {
    let canal = |c: u32| {
        let c = f64::from(c & 0xff) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * canal(rgb >> 16) + 0.7152 * canal(rgb >> 8) + 0.0722 * canal(rgb)
}

/// El contraste de WCAG entre dos colores opacos (1 a 21).
pub fn contraste(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminancia(a), luminancia(b));
    let (claro, oscuro) = if la > lb { (la, lb) } else { (lb, la) };
    (claro + 0.05) / (oscuro + 0.05)
}

/// `arriba` con alfa `alfa` puesto sobre `abajo`, opaco (para medir un
/// color translucido sobre su fondo).
pub fn mezclar(arriba: u32, alfa: f32, abajo: u32) -> u32 {
    let canal = |s: u32| {
        let (a, b) = ((arriba >> s) & 0xff, (abajo >> s) & 0xff);
        let v = a as f32 * alfa + b as f32 * (1.0 - alfa);
        (v.round().clamp(0.0, 255.0) as u32) << s
    };
    canal(16) | canal(8) | canal(0)
}

/// **Los pares de texto y fondo** que se miran: el nombre, la tinta, el
/// fondo y el minimo (4,5 el texto, 3 un icono, un borde o letra grande).
pub fn pares(a: &Aurora) -> Vec<(&'static str, u32, u32, f64)> {
    let (e, c) = (&a.esquema, &a.colores);
    let acento = if a.noche { a.acento_noche } else { e.primary };
    let ag = agente(a);
    let ba = barra(a);
    vec![
        ("texto / papel", e.on_surface, e.surface, 4.5),
        ("texto tenue / papel", e.on_surface_variant, e.surface, 4.5),
        (
            "texto / contenedor alto",
            e.on_surface,
            e.surface_container_highest,
            4.5,
        ),
        (
            "tenue / contenedor",
            e.on_surface_variant,
            e.surface_container,
            4.5,
        ),
        ("primario / papel", e.primary, e.surface, 3.0),
        ("sobre primario / primario", e.on_primary, e.primary, 4.5),
        (
            "sobre contenedor primario",
            e.on_primary_container,
            e.primary_container,
            4.5,
        ),
        (
            "sobre contenedor secundario",
            e.on_secondary_container,
            e.secondary_container,
            4.5,
        ),
        ("sobre secundario", e.on_secondary, e.secondary, 4.5),
        ("terciario / papel", e.tertiary, e.surface, 4.5),
        ("error / papel", e.error, e.surface, 4.5),
        ("borde / papel", e.outline, e.surface, 3.0),
        ("burbuja mia: tinta", c.tinta_mia, c.burbuja_mia, 4.5),
        ("burbuja mia: hora", c.hora_mia, c.burbuja_mia, 4.5),
        ("burbuja mia: enlace", c.enlace, c.burbuja_mia, 4.5),
        ("burbuja ajena: tinta", c.tinta_ajena, c.burbuja_ajena, 4.5),
        ("burbuja ajena: hora", c.hora_ajena, c.burbuja_ajena, 4.5),
        (
            "burbuja asistente: tinta",
            c.tinta_asistente,
            c.burbuja_asistente,
            4.5,
        ),
        (
            "burbuja asistente: hora",
            c.hora_asistente,
            c.burbuja_asistente,
            4.5,
        ),
        ("enlace / papel", c.enlace, e.surface, 4.5),
        ("cromo: tinta", c.cromo_tinta, c.cromo, 4.5),
        (
            "cromo elegido: tinta",
            c.cromo_tinta_elegida,
            c.cromo_elegido,
            4.5,
        ),
        (
            "pildora: tinta / arriba",
            c.pildora_tinta,
            c.pildora_arriba,
            4.5,
        ),
        (
            "pildora: tinta / abajo",
            c.pildora_tinta,
            c.pildora_abajo,
            4.5,
        ),
        ("cristal del visor: blanco", 0xFFFFFF, c.cristal_visor, 4.5),
        (
            "cristal elegido: blanco",
            0xFFFFFF,
            c.cristal_visor_elegido,
            4.5,
        ),
        ("exito / papel", c.exito, e.surface, 4.5),
        ("aviso / papel", c.aviso, e.surface, 4.5),
        ("info / papel", c.info, e.surface, 4.5),
        (
            "aviso: contenedor",
            c.sobre_aviso_contenedor,
            c.aviso_contenedor,
            4.5,
        ),
        ("codigo: tinta", e.on_surface, c.fondo_codigo, 4.5),
        ("seleccion: tinta", e.on_surface, c.seleccion, 4.5),
        ("resaltado: tinta", e.on_surface, c.resaltado, 4.5),
        ("acento lleno: blanco", 0xFFFFFF, acento, 4.5),
        ("barra: tinta", ba.tinta, ba.fondo, 4.5),
        ("barra: tenue", ba.tenue, ba.fondo, 4.5),
        ("barra: acento con blanco", 0xFFFFFF, ba.acento, 4.5),
        ("agente: texto", ag.texto, ag.fondo, 4.5),
        ("agente: tenue", ag.tenue, ag.fondo, 4.5),
        ("agente: texto / campo", ag.texto, ag.campo, 4.5),
        ("agente: enviar", ag.texto, ag.acento, 4.5),
        ("agente: grabando", ag.texto, ag.grabando, 4.5),
        ("agente: borde", ag.borde, ag.fondo, 1.5),
        ("acento / papel", acento, e.surface, 3.0),
    ]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Las pruebas que cambian el aspecto global (`fijar`, `fijar_color`)
    /// van de una en una: corren en paralelo y si no se pisan.
    fn candado() -> std::sync::MutexGuard<'static, ()> {
        static CANDADO: Mutex<()> = Mutex::new(());
        CANDADO.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn los_colores_son_los_del_movil() {
        // Una muestra de cada familia, copiada a mano de `Aurora.kt` de
        // Android 0.220 (si alguien cambia uno aqui, que sea a proposito).
        assert_eq!(ESQUEMA_DIA.primary, 0x006561);
        assert_eq!(ESQUEMA_DIA.surface, 0xEFF6FA);
        assert_eq!(ESQUEMA_NOCHE.surface, 0x141D21);
        assert_eq!(ESQUEMA_NOCHE.surface_container_highest, 0x3C464B);
        assert_eq!(COLORES_DIA.burbuja_mia, 0xBDF9F5);
        assert_eq!(COLORES_NOCHE.burbuja_asistente, 0x55465A);
        assert_eq!(COLORES_NOCHE.pildora_abajo, 0x1A3F3D);
        assert_eq!(COLORES_DIA.cristal_visor, COLORES_NOCHE.cristal_visor);
    }

    #[test]
    fn de_noche_no_hay_negro_y_los_fondos_suben_en_escalones() {
        let e = ESQUEMA_NOCHE;
        for f in [
            e.surface,
            e.surface_container_low,
            e.surface_container,
            e.surface_container_high,
            e.surface_container_highest,
        ] {
            assert_ne!(f, 0x000000);
            assert!(luminancia(f) > 0.005, "{f:06x} casi negro");
        }
        let escalera = [
            e.surface_container_lowest,
            e.surface,
            e.surface_container_low,
            e.surface_container,
            e.surface_container_high,
            e.surface_container_highest,
        ];
        for par in escalera.windows(2) {
            assert!(
                luminancia(par[1]) > luminancia(par[0]),
                "{:06x} no sube sobre {:06x}",
                par[1],
                par[0]
            );
        }
        // De dia, el papel no es blanco; lo blanco va encima.
        assert_ne!(ESQUEMA_DIA.surface, 0xFFFFFF);
        assert_eq!(ESQUEMA_DIA.surface_container_lowest, 0xFFFFFF);
    }

    #[test]
    fn todo_texto_pasa_de_aa_de_dia_y_de_noche() {
        for a in [&DIA, &NOCHE] {
            for (nombre, tinta, fondo, minimo) in pares(a) {
                let r = contraste(tinta, fondo);
                assert!(
                    r >= minimo,
                    "{} {nombre}: {r:.2} < {minimo} ({tinta:06x} sobre {fondo:06x})",
                    if a.noche { "noche" } else { "dia" }
                );
            }
        }
    }

    #[test]
    fn el_contraste_es_el_de_wcag() {
        assert!((contraste(0x000000, 0xFFFFFF) - 21.0).abs() < 1e-9);
        assert!((contraste(0x777777, 0x777777) - 1.0).abs() < 1e-9);
        // El azul de siempre de «Pegar» con blanco: el 3,2:1 que dice el movil.
        let azul = contraste(0xFFFFFF, 0x0A9AE0);
        assert!((3.0..3.4).contains(&azul), "{azul}");
        assert_eq!(mezclar(0xFFFFFF, 0.5, 0x000000), 0x808080);
    }

    #[test]
    fn sin_aurora_no_hay_juego_y_el_cristal_es_el_de_siempre() {
        let _candado = candado();
        fijar(false);
        assert!(actual().is_none() && con_noche(true).is_none());
        assert_eq!(cristal_del_visor(0x14182B), 0x14182B);
        assert_eq!(elegido_del_visor(0x0060DF), 0x0060DF);
        fijar(true);
        assert_eq!(con_noche(true), Some(&NOCHE));
        assert_eq!(cristal_del_visor(0x14182B), 0x1E2A2F);
        assert_eq!(elegido_del_visor(0x0060DF), 0x006561);
        fijar(false);
    }

    #[test]
    fn con_un_color_del_tema_aurora_va_puesto_con_sus_colores() {
        let _candado = candado();
        fijar(false);
        fijar_color(Some(0x1A73E8), false);
        assert!(activo());
        assert_eq!(semilla(), Some(0x1A73E8));
        let dia = con_noche(false).unwrap();
        assert_eq!(
            dia.esquema,
            crate::tema_de_semilla::esquema(0x1A73E8, false, false)
        );
        assert_ne!(dia.esquema, ESQUEMA_DIA);
        // El mismo juego cada vez (de la cache).
        assert!(std::ptr::eq(dia, con_noche(false).unwrap()));
        // Con el negro puro: de noche los fondos a negro; de dia, nada.
        fijar_color(Some(0x1A73E8), true);
        assert_eq!(con_noche(true).unwrap().esquema.surface, 0x000000);
        assert_ne!(con_noche(false).unwrap().esquema.surface, 0x000000);
        assert_eq!(cristal_del_visor(0x14182B), dia.colores.cristal_visor);
        // Sin color, como antes.
        fijar_color(None, true);
        assert!(!activo());
        assert_eq!(semilla(), None);
    }

    #[test]
    fn cambiar_el_aspecto_sube_la_version_y_no_cambiar_no() {
        let _candado = candado();
        let v = version();
        fijar_color(Some(0x3F51B5), false);
        let v1 = version();
        assert!(v1 > v);
        // Lo mismo otra vez: nada que repintar.
        fijar_color(Some(0x3F51B5), false);
        assert_eq!(version(), v1);
        fijar_color(Some(0x3F51B5), true);
        assert!(version() > v1);
        fijar_color(None, false);
        let v2 = version();
        avisar_cambio();
        assert!(version() > v2);
    }

    #[test]
    fn la_maqueta_se_lee_de_dia_y_de_noche() {
        let _candado = candado();
        // El boton principal y la ficha elegida, con lo de encima legible;
        // la tinta sobre la tarjeta y sobre el papel; con Aurora, con cada
        // color del tema y con el de siempre.
        let mut maquetas = vec![
            maqueta(&DIA),
            maqueta(&NOCHE),
            maqueta_clasica(false),
            maqueta_clasica(true),
        ];
        for s in [0x1A73E8, 0xD32F2F, 0xFFB300, 0x5F6368] {
            for (noche, negro) in [(false, false), (true, false), (true, true)] {
                maquetas.push(maqueta(&crate::tema_de_semilla::juego(s, noche, negro)));
            }
        }
        for m in maquetas {
            assert!(contraste(m.sobre_acento, m.acento) >= 3.0, "{m:?}");
            assert!(contraste(m.sobre_elegido, m.elegido) >= 3.0, "{m:?}");
            assert!(contraste(m.tinta, m.tarjeta) >= 4.5, "{m:?}");
            assert!(contraste(m.tinta, m.fondo) >= 4.5, "{m:?}");
            assert!(contraste(m.tenue, m.fondo) >= 3.0, "{m:?}");
        }
        // Caso negativo: la de dia y la de noche no son la misma.
        assert_ne!(maqueta(&DIA), maqueta(&NOCHE));
        assert_ne!(maqueta_clasica(false), maqueta_clasica(true));
    }

    #[test]
    fn lo_derivado_de_un_juego_se_hace_una_vez() {
        let mut veces = 0;
        let a: &'static u32 = derivado(&DIA, |a| {
            veces += 1;
            a.esquema.primary
        });
        let b: &'static u32 = derivado(&DIA, |_| 0);
        assert_eq!(veces, 1);
        assert!(std::ptr::eq(a, b));
        assert_eq!(*a, ESQUEMA_DIA.primary);
        // Otro tipo, otra cuenta.
        let c: &'static u64 = derivado(&DIA, |_| 7);
        assert_eq!(*c, 7);
    }

    #[test]
    fn la_hoja_de_la_nota_lleva_las_variables_de_dia_y_de_noche() {
        let _candado = candado();
        for noche in [false, true] {
            let v = variables_nota(noche);
            assert_eq!(v.iter().map(|x| x.0).collect::<Vec<_>>(), VARIABLES_NOTA);
            let papel = if noche { "#141d21" } else { "#eff6fa" };
            assert_eq!(v[0], ("papel", papel.to_string()));
        }
        let h = hoja_nota();
        assert!(h.starts_with(":root:root{--papel:#141d21"));
        assert!(h.contains("prefers-color-scheme: light){:root:root{--papel:#eff6fa"));
    }

    /// **La tabla de contrastes** (para el informe y `docs`):
    /// `cargo test -p pindesk-ui tabla_de_contrastes -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn tabla_de_contrastes() {
        println!("| momento | par | tinta | fondo | contraste | minimo |");
        println!("|---|---|---|---|---|---|");
        for a in [&DIA, &NOCHE] {
            for (nombre, tinta, fondo, minimo) in pares(a) {
                println!(
                    "| {} | {nombre} | `#{tinta:06X}` | `#{fondo:06X}` | {:.2} | {minimo} |",
                    if a.noche { "noche" } else { "dia" },
                    contraste(tinta, fondo)
                );
            }
        }
    }

    /// La hoja del lector de notas en `PINDESK_AURORA_SALIDA`, para ver la
    /// pagina con Aurora en un navegador:
    /// `cargo test -p pindesk-ui escribir_la_hoja_de_la_nota -- --ignored`.
    #[test]
    #[ignore]
    fn escribir_la_hoja_de_la_nota() {
        let Some(dir) = std::env::var_os("PINDESK_AURORA_SALIDA") else {
            return;
        };
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            std::path::Path::new(&dir).join("nota-aurora.css"),
            hoja_nota(),
        )
        .unwrap();
    }
}
