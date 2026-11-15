//! **Si hay alguien delante** (rendimiento, fase 2, 8-nov-2026): una sola
//! respuesta para todo el proceso, y una campana que suena cuando cambia.
//!
//! Con la sesion bloqueada (Win+L, la tapa con «bloquear», el cambio rapido
//! de usuario, una sesion remota que se desconecta) nadie mira la pantalla,
//! asi que lo de fondo que solo sirve para que lo visto este al dia puede ir
//! despacio: la sonda de sincronizar pasa de un minuto a diez, no se recorren
//! carpetas «por si acaso», Jev y Google Calendar esperan. Al desbloquear
//! suena la campana y cada hilo hace de una vez lo que tenia pendiente.
//!
//! **Con el ahorro de bateria** (o el «ahorro de energia» de Windows 11)
//! encendido pasa lo mismo, solo con lo de fondo: la interfaz no se frena
//! nunca. Quien lo usa pregunta por [`fondo_en_reposo`], que junta las dos
//! cosas.
//!
//! Quien lo sabe es Windows (`pindesk_shell::sesion` lo apunta aqui con
//! [`poner_bloqueado`]); aqui va lo que no necesita a Windows para probarse.
//! Fuera de Windows nadie lo cambia y vale siempre [`Presencia::Activo`].

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use crate::campana::Campana;

/// Ver el modulo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presencia {
    /// La sesion esta a la vista: todo a su ritmo.
    Activo,
    /// Bloqueada o desconectada: nadie mira.
    Bloqueado,
}

static BLOQUEADO: AtomicBool = AtomicBool::new(false);
/// Si el equipo va con la bateria (y no enchufado).
static EN_BATERIA: AtomicBool = AtomicBool::new(false);
/// Que avisos de ahorro estan encendidos, uno por bit ([`Ahorro`]).
static AHORRO: AtomicU8 = AtomicU8::new(0);

/// De donde viene el aviso de ahorro: Windows 10 y 11 tienen el «ahorro de
/// bateria» y Windows 11 (24H2) ademas el «ahorro de energia», que puede ir
/// tambien enchufado. Cada uno se apunta aparte; vale con que este uno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ahorro {
    Bateria,
    Energia,
}

impl Ahorro {
    fn bit(self) -> u8 {
        match self {
            Ahorro::Bateria => 1,
            Ahorro::Energia => 2,
        }
    }
}

/// Suena cada vez que [`fondo_en_reposo`] cambia (de verdad: dos «bloqueado»
/// seguidos suenan una vez).
static CAMBIO: Campana = Campana::nueva();

/// Si hay alguien delante.
pub fn presencia_del_usuario() -> Presencia {
    if BLOQUEADO.load(Ordering::SeqCst) {
        Presencia::Bloqueado
    } else {
        Presencia::Activo
    }
}

/// **Si lo de fondo va despacio**: con la sesion bloqueada o con el ahorro
/// de bateria encendido. Solo para lo de fondo: la interfaz no lo mira.
pub fn fondo_en_reposo() -> bool {
    en_reposo(
        presencia_del_usuario() == Presencia::Bloqueado,
        ahorro_de_energia(),
    )
}

/// Lo puro de [`fondo_en_reposo`].
pub fn en_reposo(bloqueado: bool, ahorro: bool) -> bool {
    bloqueado || ahorro
}

/// Si va con la bateria (para el registro y para quien quiera saberlo; por
/// si sola no estira nada: lo que estira es el ahorro).
pub fn en_bateria() -> bool {
    EN_BATERIA.load(Ordering::SeqCst)
}

/// Si algun ahorro de Windows esta encendido.
pub fn ahorro_de_energia() -> bool {
    AHORRO.load(Ordering::SeqCst) != 0
}

/// Lo apunta el aviso de Windows de la corriente.
pub fn poner_en_bateria(si: bool) -> bool {
    cambiar(|| EN_BATERIA.swap(si, Ordering::SeqCst) != si)
}

/// Lo apunta el aviso de Windows de cada ahorro. Devuelve si cambio algo.
pub fn poner_ahorro(de: Ahorro, encendido: bool) -> bool {
    cambiar(|| {
        let antes = if encendido {
            AHORRO.fetch_or(de.bit(), Ordering::SeqCst)
        } else {
            AHORRO.fetch_and(!de.bit(), Ordering::SeqCst)
        };
        (antes & de.bit() != 0) != encendido
    })
}

/// La campana: suena al entrar y al salir del reposo.
pub fn campana() -> &'static Campana {
    &CAMBIO
}

/// Lo apunta quien sabe (el aviso de Windows). Devuelve si cambio algo.
pub fn poner_bloqueado(bloqueado: bool) -> bool {
    cambiar(|| BLOQUEADO.swap(bloqueado, Ordering::SeqCst) != bloqueado)
}

/// Hace el cambio y, si con el cambio el reposo es otro, toca la campana.
fn cambiar(f: impl FnOnce() -> bool) -> bool {
    let antes = fondo_en_reposo();
    let cambio = f();
    if antes != fondo_en_reposo() {
        CAMBIO.tocar();
    }
    cambio
}

/// **El periodo de un hilo de fondo**: `normal` con alguien delante y
/// `en_reposo` sin nadie.
pub fn periodo(normal: Duration, en_reposo: Duration) -> Duration {
    elegir(fondo_en_reposo(), normal, en_reposo)
}

/// Lo puro de [`periodo`].
pub fn elegir(reposo: bool, normal: Duration, en_reposo: Duration) -> Duration {
    if reposo { en_reposo } else { normal }
}

/// **Que avise a `f` al salir del reposo** (desbloquear, apagar el ahorro): lo que se dejo
/// para luego se hace ya. Corre en el hilo que lo apunta (el de la ventana
/// de mensajes): `f` tiene que ser corta, despertar a alguien y volver.
/// Devuelve el numero para soltarla (`campana().dejar`).
pub fn al_volver(f: impl Fn() + Send + 'static) -> u64 {
    CAMBIO.oir(move || {
        if !fondo_en_reposo() {
            f();
        }
    })
}

/// **Dormir lo de fondo**: [`periodo`] de una vez, o menos si cambia el
/// reposo (al desbloquear se vuelve enseguida). Para un hilo que solo espera
/// a su latido.
pub fn dormir(normal: Duration, en_reposo: Duration) {
    let v = CAMBIO.version();
    CAMBIO.esperar(v, periodo(normal, en_reposo));
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn el_reposo_es_bloqueada_o_con_ahorro() {
        assert!(!en_reposo(false, false), "caso negativo");
        assert!(en_reposo(true, false));
        assert!(en_reposo(false, true));
        assert!(en_reposo(true, true));
    }

    #[test]
    fn el_periodo_se_estira_solo_en_reposo() {
        let n = Duration::from_secs(60);
        let r = Duration::from_secs(600);
        assert_eq!(elegir(false, n, r), n, "caso negativo: con alguien delante");
        assert_eq!(elegir(true, n, r), r);
    }

    /// Todo en una prueba: el estado es del proceso y las pruebas corren a
    /// la par.
    #[test]
    fn bloquear_suena_una_vez_y_al_volver_avisa_solo_al_desbloquear() {
        poner_bloqueado(false);
        let vueltas = Arc::new(AtomicUsize::new(0));
        let v2 = vueltas.clone();
        let id = al_volver(move || {
            v2.fetch_add(1, Ordering::SeqCst);
        });
        let antes = campana().version();
        assert!(!poner_bloqueado(false), "caso negativo: ya estaba asi");
        assert_eq!(campana().version(), antes, "sin cambio no suena");
        assert!(poner_bloqueado(true));
        assert_eq!(presencia_del_usuario(), Presencia::Bloqueado);
        assert!(fondo_en_reposo());
        assert!(!poner_bloqueado(true), "dos bloqueos seguidos: uno");
        assert_eq!(campana().version(), antes + 1);
        assert_eq!(vueltas.load(Ordering::SeqCst), 0, "al bloquear no avisa");
        assert!(poner_bloqueado(false));
        assert_eq!(vueltas.load(Ordering::SeqCst), 1, "al desbloquear, si");
        assert_eq!(presencia_del_usuario(), Presencia::Activo);

        // **El ahorro**: igual que bloquear, y los dos avisos se juntan.
        let antes = campana().version();
        assert!(!poner_en_bateria(false));
        assert!(poner_en_bateria(true));
        assert!(en_bateria());
        assert!(
            !fondo_en_reposo(),
            "caso negativo: la bateria sola no estira"
        );
        assert_eq!(campana().version(), antes, "ni suena");
        assert!(poner_ahorro(Ahorro::Bateria, true));
        assert!(fondo_en_reposo());
        assert!(poner_ahorro(Ahorro::Energia, true));
        assert_eq!(campana().version(), antes + 1, "el segundo ahorro no suena");
        assert!(poner_ahorro(Ahorro::Bateria, false));
        assert!(fondo_en_reposo(), "queda el de energia");
        assert_eq!(vueltas.load(Ordering::SeqCst), 1);
        assert!(!poner_ahorro(Ahorro::Bateria, false));
        assert!(poner_ahorro(Ahorro::Energia, false));
        assert!(!fondo_en_reposo());
        assert_eq!(vueltas.load(Ordering::SeqCst), 2, "al apagarlo, vuelve");
        poner_en_bateria(false);
        campana().dejar(id);
    }
}
