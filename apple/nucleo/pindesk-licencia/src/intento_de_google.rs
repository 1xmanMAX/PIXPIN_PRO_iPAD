//! **Un intento de entrar con Google a la vez, y solo el vigente cuenta**
//! (Android 0.254, `IntentoDeGoogle.kt`: «toco una cuenta y no pasa nada;
//! vuelve a salir la lista»).
//!
//! En el PC se entra con el navegador y pulsar «Entrar» otra vez mientras se
//! espera corta la espera anterior y empieza otra. El intento cortado volvia
//! despues con «cancelado» y dejaba la cuenta como si ya no se esperara: la
//! ventana dejaba de esperar con el navegador aun abierto, sin decir nada.
//! Ahora cada intento lleva su turno ([`Intento::empezar`]) y lo que contesta
//! uno que ya no es el vigente no toca nada ([`Intento::terminar`]). Nada
//! vuelve a abrir el navegador solo: otro intento es siempre a mano.

/// El estado de los intentos, uno por proceso.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Intento {
    turno: u64,
    entrando: bool,
}

impl Intento {
    /// Sin ningun intento (para un `static`).
    pub const fn nuevo() -> Intento {
        Intento {
            turno: 0,
            entrando: false,
        }
    }

    /// Un intento nuevo (corta el que hubiera): su turno.
    pub fn empezar(&mut self) -> u64 {
        self.turno += 1;
        self.entrando = true;
        self.turno
    }

    /// Acaba el intento `turno`. `true` si es el vigente y su resultado
    /// cuenta; `false` si otro lo sustituyo (su resultado se tira).
    pub fn terminar(&mut self, turno: u64) -> bool {
        if turno != self.turno || !self.entrando {
            return false;
        }
        self.entrando = false;
        true
    }

    /// Si hay un intento esperando.
    pub fn entrando(&self) -> bool {
        self.entrando
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `IntentoDeGoogleTest` que valen en el PC.
    use super::*;

    #[test]
    fn el_intento_cortado_no_toca_al_nuevo() {
        let mut i = Intento::default();
        let primero = i.empezar();
        let segundo = i.empezar();
        // El primero vuelve «cancelado»: no cuenta y se sigue esperando.
        assert!(!i.terminar(primero));
        assert!(i.entrando());
        assert!(i.terminar(segundo));
        assert!(!i.entrando());
    }

    #[test]
    fn un_intento_acaba_una_sola_vez() {
        let mut i = Intento::default();
        let t = i.empezar();
        assert!(i.terminar(t));
        // Caso negativo: lo mismo otra vez ya no cuenta.
        assert!(!i.terminar(t));
        assert!(!Intento::default().entrando());
    }
}
