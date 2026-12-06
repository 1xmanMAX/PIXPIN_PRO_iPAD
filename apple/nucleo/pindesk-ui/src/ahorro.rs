//! **El ahorro de energia de la interfaz** (rendimiento, P10, 9-nov-2026).
//!
//! `pindesk_sistema::presencia` ya frena lo de fondo con el ahorro de
//! bateria de Windows; la interfaz no se frenaba nunca. Aqui se decide, en
//! un solo sitio, que adornos se quitan para gastar menos: cada uno es una
//! bandera de [`Ahorro`], y quien pinta pregunta por la suya con
//! [`ahorra`]:
//!
//! - [`Ahorro::ANIMACIONES`]: lo que se mueve solo (el parpadeo de la
//!   rayita, el giro de sincronizar a paso lento, los saltos animados).
//! - [`Ahorro::RUEDA_SUAVE`]: la rueda del historial salta en vez de
//!   deslizarse.
//! - [`Ahorro::FONDO_VIVO`]: los fondos que se mueven se quedan quietos.
//! - [`Ahorro::PRECARGA`]: se lee por adelantado la mitad.
//! - [`Ahorro::EFECTOS`]: los fundidos y las apariciones son al momento.
//!
//! Lo que se ahorra junta tres cosas ([`combinar`]):
//!
//! 1. **El ajuste** («Ahorro de energia», [`Modo`]): *Automatico* (de
//!    fabrica), *Siempre* o *Nunca*.
//! 2. **El ahorro de Windows** (`presencia::ahorro_de_energia()`: el de
//!    bateria o el de energia de Windows 11). En automatico, con el puesto
//!    se ahorra todo.
//! 3. **El nivel Ligero** del equipo: en automatico quita lo que solo
//!    adorna ([`Ahorro::DE_LIGERO`]) y deja lo que hace que se sienta
//!    rapido (la rueda suave, la precarga).
//!
//! **Cada una se puede elegir** (Android v0.200, «las optimizaciones con
//! nombre»): Ajustes → General → Rendimiento las lista por su nombre con
//! *Automatico* (lo de arriba), *Activada* o *Desactivada*
//! ([`fijar_elecciones`]); lo elegido manda sobre lo automatico. Ademas de
//! las de arriba hay dos que no son de bateria sino de aligerar:
//!
//! - [`Ahorro::DETALLE`]: los planos y el 3D, con menos detalle mientras se
//!   mueven. En automatico lo decide lo medido (la capa de los planos baja
//!   el detalle sola si los fotogramas no llegan); quien la pinta pregunta
//!   por [`eleccion`]: `None` es «segun vaya».
//! - [`Ahorro::IMAGENES`]: las imagenes del lienzo a menor resolucion (2048
//!   de lado en vez de 4096). En automatico, en modo cuidadoso
//!   ([`fijar_cuidadoso`]).
//! - [`Ahorro::PDF_LIGERO`] (Android `44f5afd6`, «PDF: dibujo ligero»): las
//!   hojas de un PDF las pinta `Windows.Data.Pdf` (una imagen por hoja) en
//!   vez del motor propio (nitido a cualquier aumento). En automatico, en la
//!   gama baja ([`crate::rendimiento::gama`]); desactivada, siempre nitido.
//!
//! Lo decidido se publica en un atomico con un numero de cambios
//! ([`version`]): un bucle que guarde el numero sabe sin mas cuentas si
//! tiene que repintar porque cambio el ahorro.
//!
//! Lo fijan quien lee los ajustes ([`fijar_modo`]) y `main` con el nivel
//! ([`fijar_ligero`]); el de Windows se mira cada vez. Sin fijar nada (las
//! pruebas), automatico y sin Ligero: no se ahorra nada salvo que Windows
//! lo pida.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

/// **Lo que se ahorra**: un conjunto de banderas. Ver el modulo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Ahorro(u8);

impl Ahorro {
    /// Nada: todo a su gusto.
    pub const NADA: Ahorro = Ahorro(0);
    /// Lo que se mueve solo.
    pub const ANIMACIONES: Ahorro = Ahorro(1);
    /// La rueda del historial salta en vez de deslizarse.
    pub const RUEDA_SUAVE: Ahorro = Ahorro(2);
    /// Los fondos que se mueven, quietos.
    pub const FONDO_VIVO: Ahorro = Ahorro(4);
    /// La precarga, a la mitad.
    pub const PRECARGA: Ahorro = Ahorro(8);
    /// Fundidos y apariciones al momento.
    pub const EFECTOS: Ahorro = Ahorro(16);
    /// Todo lo de arriba (lo de la bateria).
    pub const TODO: Ahorro = Ahorro(1 | 2 | 4 | 8 | 16);
    /// Los planos y el 3D con menos detalle mientras se mueven.
    pub const DETALLE: Ahorro = Ahorro(32);
    /// Las imagenes a menor resolucion.
    pub const IMAGENES: Ahorro = Ahorro(64);
    /// Las hojas de los PDF con el dibujo de Windows, no con el propio.
    pub const PDF_LIGERO: Ahorro = Ahorro(128);
    /// Todas las banderas.
    pub const TODAS: Ahorro = Ahorro(255);
    /// Lo que se quita en nivel Ligero (en automatico): lo que solo
    /// adorna. La rueda suave y la precarga se quedan: son lo que hace que
    /// un equipo modesto se sienta rapido.
    pub const DE_LIGERO: Ahorro = Ahorro(4 | 16);

    /// Si se ahorra todo `otro`.
    pub const fn contiene(self, otro: Ahorro) -> bool {
        self.0 & otro.0 == otro.0
    }

    /// Lo de los dos.
    pub const fn con(self, otro: Ahorro) -> Ahorro {
        Ahorro(self.0 | otro.0)
    }

    /// Si no se ahorra nada.
    pub const fn nada(self) -> bool {
        self.0 == 0
    }

    /// Los bits, para guardarlo en un atomico.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// De los bits (los que no son banderas se caen).
    pub const fn de_bits(b: u8) -> Ahorro {
        Ahorro(b & Ahorro::TODAS.0)
    }

    /// Lo de `self` que no esta en `otro`.
    pub const fn sin(self, otro: Ahorro) -> Ahorro {
        Ahorro(self.0 & !otro.0)
    }
}

impl std::ops::BitOr for Ahorro {
    type Output = Ahorro;
    fn bitor(self, otro: Ahorro) -> Ahorro {
        self.con(otro)
    }
}

/// **El ajuste** «Ahorro de energia».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Modo {
    /// Con el ahorro de Windows, todo; en nivel Ligero, los adornos.
    #[default]
    Automatico,
    /// Siempre todo, aunque este enchufado.
    Siempre,
    /// Nunca nada, aunque Windows este ahorrando.
    Nunca,
}

impl Modo {
    fn bits(self) -> u8 {
        match self {
            Modo::Automatico => 0,
            Modo::Siempre => 1,
            Modo::Nunca => 2,
        }
    }

    fn de_bits(b: u8) -> Modo {
        match b {
            1 => Modo::Siempre,
            2 => Modo::Nunca,
            _ => Modo::Automatico,
        }
    }
}

/// **Lo puro**: lo que se ahorra con el ajuste `modo`, con el ahorro de
/// Windows `windows` y con el equipo en nivel Ligero (`ligero`).
pub fn combinar(modo: Modo, windows: bool, ligero: bool) -> Ahorro {
    match modo {
        Modo::Nunca => Ahorro::NADA,
        Modo::Siempre => Ahorro::TODO,
        Modo::Automatico if windows => Ahorro::TODO,
        Modo::Automatico if ligero => Ahorro::DE_LIGERO,
        Modo::Automatico => Ahorro::NADA,
    }
}

/// **Con lo elegido a mano**: lo automatico, mas lo `si`, menos lo `no`.
pub fn con_elecciones(auto: Ahorro, si: Ahorro, no: Ahorro) -> Ahorro {
    auto.sin(no).con(si)
}

/// Lo automatico de las que no son de bateria: las imagenes, en modo
/// cuidadoso; el dibujo ligero de los PDF, en la gama baja (`baja`, como
/// Android); el detalle, segun lo medido: nunca forzado.
pub fn automatico_extra(cuidadoso: bool, baja: bool) -> Ahorro {
    let mut a = Ahorro::NADA;
    if cuidadoso {
        a = a.con(Ahorro::IMAGENES);
    }
    if baja {
        a = a.con(Ahorro::PDF_LIGERO);
    }
    a
}

static MODO: AtomicU8 = AtomicU8::new(0);
static LIGERO: AtomicBool = AtomicBool::new(false);
static CUIDADOSO: AtomicBool = AtomicBool::new(false);
/// Lo elegido a mano: activadas y desactivadas.
static SI: AtomicU8 = AtomicU8::new(0);
static NO: AtomicU8 = AtomicU8::new(0);

/// Lo elegido en Ajustes → General → Rendimiento: `si`, activadas; `no`,
/// desactivadas; lo demas, automatico. Vale al momento.
pub fn fijar_elecciones(si: Ahorro, no: Ahorro) {
    SI.store(si.bits(), Ordering::SeqCst);
    NO.store(no.sin(si).bits(), Ordering::SeqCst);
    let _ = actual();
}

/// Lo elegido para `que` (una bandera): `Some(true)` activada a mano,
/// `Some(false)` desactivada, `None` automatica. Para quien tiene su propio
/// automatico (los planos, que miden).
pub fn eleccion(que: Ahorro) -> Option<bool> {
    if Ahorro::de_bits(SI.load(Ordering::SeqCst)).contiene(que) {
        Some(true)
    } else if Ahorro::de_bits(NO.load(Ordering::SeqCst)).contiene(que) {
        Some(false)
    } else {
        None
    }
}

/// Lo fija `main` con la memoria del equipo (`pindesk_render::memoria`).
pub fn fijar_cuidadoso(si: bool) {
    CUIDADOSO.store(si, Ordering::SeqCst);
    let _ = actual();
}

/// **Lo que se haria en automatico ahora** (sin lo elegido a mano): para
/// que Ajustes diga «En automatico, aqui: activada».
pub fn automatico() -> Ahorro {
    combinar(
        modo(),
        pindesk_sistema::presencia::ahorro_de_energia(),
        LIGERO.load(Ordering::SeqCst),
    )
    .con(automatico_extra(
        CUIDADOSO.load(Ordering::SeqCst),
        crate::rendimiento::gama() == crate::rendimiento::Gama::Baja,
    ))
}
/// Lo ultimo publicado y cuantas veces cambio.
static PUBLICADO: AtomicU8 = AtomicU8::new(0);
static VERSION: AtomicU64 = AtomicU64::new(0);

/// Lo fija quien lee los ajustes, al arrancar y al cambiarlos.
pub fn fijar_modo(modo: Modo) {
    MODO.store(modo.bits(), Ordering::SeqCst);
    let _ = actual();
}

/// El ajuste de ahora.
pub fn modo() -> Modo {
    Modo::de_bits(MODO.load(Ordering::SeqCst))
}

/// Lo fija `main` con el nivel decidido (no cambia en caliente).
pub fn fijar_ligero(ligero: bool) {
    LIGERO.store(ligero, Ordering::SeqCst);
    let _ = actual();
}

/// **Lo que se ahorra ahora**, mirando tambien el ahorro de Windows. Si
/// cambio desde la ultima vez, sube [`version`].
pub fn actual() -> Ahorro {
    let a = con_elecciones(
        automatico(),
        Ahorro::de_bits(SI.load(Ordering::SeqCst)),
        Ahorro::de_bits(NO.load(Ordering::SeqCst)),
    );
    publicar(a);
    a
}

/// Lo apunta y, si es otro que lo apuntado, sube el numero.
fn publicar(a: Ahorro) {
    if PUBLICADO.swap(a.bits(), Ordering::SeqCst) != a.bits() {
        VERSION.fetch_add(1, Ordering::SeqCst);
    }
}

/// **Si se ahorra `que`** ahora (una bandera o varias juntas).
pub fn ahorra(que: Ahorro) -> bool {
    actual().contiene(que)
}

/// **El numero de cambios** de lo ahorrado: cambia cada vez que cambia
/// [`actual`]. Para un bucle que repinta al cambiar.
pub fn version() -> u64 {
    let _ = actual();
    VERSION.load(Ordering::SeqCst)
}

/// **La precarga con el ahorro**: `n` (cuanto se lee por adelantado de
/// normal) o la mitad (al menos uno si `n` no era cero) si se ahorra
/// [`Ahorro::PRECARGA`].
pub fn precarga(n: usize, a: Ahorro) -> usize {
    if a.contiene(Ahorro::PRECARGA) && n > 0 {
        n.div_ceil(2)
    } else {
        n
    }
}

/// **Cada cuanto repinta algo que gira o late** (`normal_ms`), con el
/// ahorro: con [`Ahorro::ANIMACIONES`], como mucho cuatro veces por
/// segundo (se sigue viendo que se mueve, sin despertar 30 veces).
pub fn paso_de_animacion(normal_ms: u32, a: Ahorro) -> u32 {
    if a.contiene(Ahorro::ANIMACIONES) {
        normal_ms.max(PASO_CON_AHORRO_MS)
    } else {
        normal_ms
    }
}

/// El paso de una animacion que no se quita del todo, con ahorro.
pub const PASO_CON_AHORRO_MS: u32 = 250;

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_elegido_a_mano_manda_sobre_lo_automatico() {
        let auto = combinar(Modo::Automatico, false, true).con(automatico_extra(true, false));
        assert!(auto.contiene(Ahorro::IMAGENES | Ahorro::FONDO_VIVO));
        // Desactivar una automatica la quita; activar otra la pone.
        let a = con_elecciones(auto, Ahorro::RUEDA_SUAVE, Ahorro::IMAGENES);
        assert!(a.contiene(Ahorro::RUEDA_SUAVE) && !a.contiene(Ahorro::IMAGENES));
        assert!(a.contiene(Ahorro::FONDO_VIVO), "lo demas, como estaba");
        // Caso negativo: sin elegir nada, lo automatico tal cual; y fuera de
        // modo cuidadoso las imagenes no se reducen.
        assert_eq!(con_elecciones(auto, Ahorro::NADA, Ahorro::NADA), auto);
        assert!(automatico_extra(false, false).nada());
        // El detalle nunca se fuerza en automatico: lo deciden los planos.
        assert!(!auto.contiene(Ahorro::DETALLE));
        // El dibujo ligero de los PDF, solo en la gama baja (Android
        // `PDF_LIGERO`); en las demas, nitido salvo que se elija.
        assert!(!auto.contiene(Ahorro::PDF_LIGERO));
        assert_eq!(automatico_extra(false, true), Ahorro::PDF_LIGERO);
        let nitido = con_elecciones(
            automatico_extra(false, true),
            Ahorro::NADA,
            Ahorro::PDF_LIGERO,
        );
        assert!(!nitido.contiene(Ahorro::PDF_LIGERO), "desactivada manda");
    }

    #[test]
    fn el_ajuste_manda_sobre_windows_y_el_nivel() {
        for w in [false, true] {
            for l in [false, true] {
                assert_eq!(combinar(Modo::Nunca, w, l), Ahorro::NADA);
                assert_eq!(combinar(Modo::Siempre, w, l), Ahorro::TODO);
            }
        }
    }

    #[test]
    fn en_automatico_windows_ahorra_todo_y_ligero_solo_los_adornos() {
        assert_eq!(
            combinar(Modo::Automatico, false, false),
            Ahorro::NADA,
            "caso negativo: un equipo normal enchufado no ahorra"
        );
        assert_eq!(combinar(Modo::Automatico, true, false), Ahorro::TODO);
        assert_eq!(combinar(Modo::Automatico, true, true), Ahorro::TODO);
        let l = combinar(Modo::Automatico, false, true);
        assert!(l.contiene(Ahorro::FONDO_VIVO) && l.contiene(Ahorro::EFECTOS));
        assert!(!l.contiene(Ahorro::RUEDA_SUAVE), "la rueda suave se queda");
        assert!(!l.contiene(Ahorro::PRECARGA));
        assert!(!l.contiene(Ahorro::ANIMACIONES));
    }

    #[test]
    fn las_banderas_se_juntan_y_se_preguntan() {
        let a = Ahorro::ANIMACIONES | Ahorro::EFECTOS;
        assert!(a.contiene(Ahorro::ANIMACIONES));
        assert!(a.contiene(Ahorro::ANIMACIONES | Ahorro::EFECTOS));
        assert!(!a.contiene(Ahorro::ANIMACIONES | Ahorro::PRECARGA));
        assert!(Ahorro::NADA.nada());
        assert!(!a.nada());
        assert!(Ahorro::TODO.contiene(a));
        assert_eq!(Ahorro::de_bits(0xff), Ahorro::TODAS);
        assert!(Ahorro::TODAS.contiene(Ahorro::TODO | Ahorro::DETALLE | Ahorro::IMAGENES));
        assert!(Ahorro::TODAS.contiene(Ahorro::PDF_LIGERO));
        assert_eq!(a.sin(Ahorro::EFECTOS), Ahorro::ANIMACIONES);
        assert_eq!(Ahorro::de_bits(a.bits()), a);
    }

    #[test]
    fn la_precarga_a_la_mitad_y_las_animaciones_a_paso_lento() {
        assert_eq!(precarga(6, Ahorro::NADA), 6);
        assert_eq!(precarga(6, Ahorro::PRECARGA), 3);
        assert_eq!(precarga(5, Ahorro::TODO), 3);
        assert_eq!(precarga(1, Ahorro::TODO), 1);
        assert_eq!(precarga(0, Ahorro::TODO), 0);
        assert_eq!(paso_de_animacion(33, Ahorro::NADA), 33);
        assert_eq!(paso_de_animacion(33, Ahorro::EFECTOS), 33);
        assert_eq!(paso_de_animacion(33, Ahorro::ANIMACIONES), 250);
        assert_eq!(paso_de_animacion(1000, Ahorro::ANIMACIONES), 1000);
    }

    #[test]
    fn modo_de_ida_y_vuelta() {
        for m in [Modo::Automatico, Modo::Siempre, Modo::Nunca] {
            assert_eq!(Modo::de_bits(m.bits()), m);
        }
        assert_eq!(Modo::de_bits(77), Modo::Automatico);
    }

    /// Todo lo global en una prueba: el estado es del proceso.
    #[test]
    fn publicar_sube_la_version_solo_al_cambiar() {
        fijar_modo(Modo::Automatico);
        fijar_ligero(false);
        let v = version();
        assert_eq!(version(), v, "caso negativo: sin cambios no sube");
        fijar_modo(Modo::Siempre);
        assert_eq!(actual(), Ahorro::TODO);
        assert!(ahorra(Ahorro::RUEDA_SUAVE));
        assert_eq!(version(), v + 1);
        fijar_modo(Modo::Siempre);
        assert_eq!(version(), v + 1, "el mismo ajuste otra vez: igual");
        fijar_modo(Modo::Nunca);
        fijar_ligero(true);
        assert_eq!(actual(), Ahorro::NADA, "nunca manda sobre ligero");
        assert_eq!(modo(), Modo::Nunca);
        fijar_modo(Modo::Automatico);
        if !pindesk_sistema::presencia::ahorro_de_energia() {
            assert_eq!(actual(), Ahorro::DE_LIGERO);
        }
        fijar_ligero(false);
        let _ = actual();
    }
}
