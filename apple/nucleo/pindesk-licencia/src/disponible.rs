//! **Que funciones se ven y cuales se pueden usar** (7-nov-2026), como
//! `Disponible.kt` de Android.
//!
//! - **La edicion completa** (`main`): todo se ve y se usa; el catalogo no
//!   manda y no hay avisos de Pro (`Disponible.todoAbierto`).
//! - **La restringida** (su rama): manda el catalogo firmado del servidor;
//!   sin servidor, o hasta que llega el primero, el de fabrica
//!   ([`crate::funciones::DE_FABRICA`]). Cada funcion es:
//!   - **oculta**: no se ve, ni con candado, y nada suyo arranca de fondo;
//!   - **gratis**: para todos;
//!   - **pro**: con la licencia Pro o la prueba de 30 dias, o regalada.
//!
//! Nunca se borra nada del usuario: si algo pasa a Pro u oculto, lo suyo
//! sigue en su disco.

use crate::documentos::{Catalogo, Licencia};
use crate::funciones::{self, Estado};

/// **La edicion** de esta compilacion (el fichero `edicion.txt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edicion {
    /// `main` (y `microsoft-store`): todo abierto.
    #[default]
    Completa,
    /// La rama `restringida`: el catalogo decide.
    Restringida,
}

impl Edicion {
    /// De `edicion.txt` (una palabra; mayusculas y espacios dan igual).
    pub fn de_texto(s: &str) -> Option<Edicion> {
        match s.trim().to_ascii_lowercase().as_str() {
            "completa" => Some(Edicion::Completa),
            "restringida" => Some(Edicion::Restringida),
            _ => None,
        }
    }

    pub fn texto(self) -> &'static str {
        match self {
            Edicion::Completa => "completa",
            Edicion::Restringida => "restringida",
        }
    }
}

/// **Todo abierto** (sin catalogo ni Pro), como `Disponible.abiertoPorEdicion`
/// de Android (7-dic-2026): la completa siempre; la restringida, mientras
/// `todo_gratis` (el interruptor `TODO_GRATIS` de la compilacion) este
/// encendido. Con el apagado, la restringida vuelve a hacer caso al catalogo
/// firmado, a la licencia Pro y a la prueba de 30 dias, sin reescribir nada.
pub fn abierto_por_edicion(edicion: Edicion, todo_gratis: bool) -> bool {
    todo_gratis || edicion != Edicion::Restringida
}

/// **Lo de ahora**: la edicion, el ultimo catalogo bueno y la licencia.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Disponible {
    pub edicion: Edicion,
    pub catalogo: Option<Catalogo>,
    pub licencia: Option<Licencia>,
}

impl Disponible {
    pub fn nuevo(edicion: Edicion) -> Disponible {
        Disponible {
            edicion,
            ..Default::default()
        }
    }

    /// Si todo esta abierto (la edicion completa).
    pub fn todo_abierto(&self) -> bool {
        self.edicion == Edicion::Completa
    }

    /// El estado de `id` en el catalogo (o el de fabrica).
    pub fn estado(&self, id: &str) -> Estado {
        match &self.catalogo {
            Some(c) => c
                .funciones
                .get(id)
                .map_or_else(|| funciones::de_fabrica(id), |f| f.estado),
            None => funciones::de_fabrica(id),
        }
    }

    /// La licencia si sigue al dia.
    pub fn licencia_vigente(&self, ahora_ms: i64) -> Option<&Licencia> {
        self.licencia.as_ref().filter(|l| l.vigente(ahora_ms))
    }

    /// Si tiene Pro (pagado o la prueba) con la licencia al dia.
    pub fn con_pro(&self, ahora_ms: i64) -> bool {
        self.licencia_vigente(ahora_ms)
            .is_some_and(|l| l.plan.con_pro())
    }

    fn regalada(&self, id: &str, ahora_ms: i64) -> bool {
        self.licencia_vigente(ahora_ms)
            .is_some_and(|l| l.regaladas.iter().any(|r| r == id))
    }

    /// Si el panel se la quito a esta cuenta (Android v0.192.0): aunque la
    /// licencia ya no este al dia, lo quitado sigue quitado.
    fn quitada(&self, id: &str) -> bool {
        self.licencia
            .as_ref()
            .is_some_and(|l| l.quitadas.iter().any(|q| q == id))
    }

    /// **Si se ve** (en la bandeja, los menus, los atajos…). Oculta, o
    /// quitada a esta cuenta: no se ve en absoluto y no arranca nada suyo.
    pub fn ve(&self, id: &str, ahora_ms: i64) -> bool {
        self.todo_abierto()
            || (!self.quitada(id)
                && (self.regalada(id, ahora_ms) || self.estado(id) != Estado::Oculta))
    }

    /// **Si se puede usar ya.** Una de Pro sin Pro se ve, pero al tocarla se
    /// ofrece Pro.
    pub fn puede(&self, id: &str, ahora_ms: i64) -> bool {
        self.todo_abierto()
            || (!self.quitada(id)
                && (self.regalada(id, ahora_ms)
                    || match self.estado(id) {
                        Estado::Gratis => true,
                        Estado::Pro => self.con_pro(ahora_ms),
                        Estado::Oculta => false,
                    }))
    }

    /// **Que incluye Pro**: las del catalogo que ahora son Pro (id y
    /// nombre). Vacio en la completa (no se ensena).
    pub fn de_pro(&self) -> Vec<(String, Option<String>)> {
        if self.todo_abierto() {
            return Vec::new();
        }
        self.catalogo
            .as_ref()
            .map(|c| {
                c.funciones
                    .iter()
                    .filter(|(_, f)| f.estado == Estado::Pro)
                    .map(|(id, f)| (id.clone(), f.nombre.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// El aviso del panel para `id` («Desde el 14 sera parte de Pro»), si
    /// tiene. En la completa, ninguno.
    pub fn aviso(&self, id: &str) -> Option<String> {
        if self.todo_abierto() {
            return None;
        }
        self.catalogo.as_ref()?.funciones.get(id)?.aviso.clone()
    }

    /// El nombre del panel para `id`, si tiene.
    pub fn nombre(&self, id: &str) -> Option<String> {
        self.catalogo.as_ref()?.funciones.get(id)?.nombre.clone()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::documentos::{Ficha, Plan};
    use crate::funciones::*;

    #[test]
    fn todo_abierto_por_edicion_y_por_el_interruptor() {
        assert!(abierto_por_edicion(Edicion::Completa, false));
        assert!(abierto_por_edicion(Edicion::Completa, true));
        assert!(abierto_por_edicion(Edicion::Restringida, true));
        // Solo la restringida con los pagos encendidos mira el catalogo.
        assert!(!abierto_por_edicion(Edicion::Restringida, false));
    }

    fn catalogo(de: &[(&str, Estado)]) -> Catalogo {
        Catalogo {
            funciones: de
                .iter()
                .map(|(id, e)| {
                    (
                        id.to_string(),
                        Ficha {
                            estado: *e,
                            nombre: None,
                            proximo: None,
                            aviso: None,
                        },
                    )
                })
                .collect(),
            ..Default::default()
        }
    }

    fn licencia(plan: Plan, vence: i64, regaladas: &[&str]) -> Licencia {
        Licencia {
            uid: "g-1".into(),
            cuenta: "ana@x.pe".into(),
            nombre: None,
            plan,
            hasta: None,
            regaladas: regaladas.iter().map(|s| s.to_string()).collect(),
            quitadas: Vec::new(),
            bloqueada: false,
            emitida: 0,
            vence,
        }
    }

    #[test]
    fn la_completa_lo_abre_todo_y_no_ensena_pro() {
        let mut d = Disponible::nuevo(Edicion::Completa);
        d.catalogo = Some(catalogo(&[
            (CHATS, Estado::Pro),
            (SINCRONIZAR, Estado::Oculta),
        ]));
        for id in DE_ANDROID.iter().chain(WINDOWS.iter()) {
            assert!(d.ve(id, 0) && d.puede(id, 0), "{id}");
        }
        assert!(d.de_pro().is_empty());
    }

    #[test]
    fn la_restringida_sin_servidor_es_la_de_fabrica() {
        let d = Disponible::nuevo(Edicion::Restringida);
        assert!(d.ve(VISORES, 0) && d.puede(VISORES, 0));
        assert!(d.puede(TAREAS, 0) && d.puede(CUENTA, 0));
        // Desde la revision 3 del catalogo (Android 0.184.0): el asistente,
        // los pines y PinDesk en Flow, ocultos.
        assert!(!d.ve(ASISTENTE, 0) && !d.ve(PINES, 0) && !d.ve(FLOW, 0));
        assert!(!d.ve(CHATS, 0) && !d.puede(CHATS, 0));
        assert!(!d.ve(PLANOS_CAD, 0));
    }

    /// **La voz en la nube** (`voz.nube`, revision 5 del catalogo): un
    /// catalogo de antes que no la trae no la quita; quitada a la cuenta, o
    /// oculta y sin regalar, no; el modo «ilimitado» o «limitado» del panel
    /// la regala aunque este oculta.
    #[test]
    fn la_voz_en_la_nube_se_respeta_y_un_catalogo_de_antes_no_la_quita() {
        let mut d = Disponible::nuevo(Edicion::Restringida);
        assert!(d.puede(VOZ_NUBE, 0));
        d.catalogo = Some(catalogo(&[(CHATS, Estado::Pro)]));
        assert!(d.puede(VOZ_NUBE, 0));
        d.catalogo = Some(catalogo(&[(VOZ_NUBE, Estado::Oculta)]));
        assert!(!d.puede(VOZ_NUBE, 0));
        d.licencia = Some(licencia(Plan::Gratis, 100, &[VOZ_NUBE]));
        assert!(d.puede(VOZ_NUBE, 0));
        d.catalogo = Some(catalogo(&[(VOZ_NUBE, Estado::Gratis)]));
        let mut l = licencia(Plan::Gratis, 100, &[]);
        l.quitadas = vec![VOZ_NUBE.to_string()];
        d.licencia = Some(l);
        assert!(!d.puede(VOZ_NUBE, 0));
    }

    #[test]
    fn el_catalogo_manda_y_pro_pide_licencia_al_dia() {
        let mut d = Disponible::nuevo(Edicion::Restringida);
        d.catalogo = Some(catalogo(&[(CHATS, Estado::Pro), (VISORES, Estado::Oculta)]));
        // Lo que el catalogo no nombra: el de fabrica.
        assert!(d.puede(TAREAS, 0) && !d.ve(PINES, 0));
        assert!(!d.ve(VISORES, 0));
        assert!(d.ve(CHATS, 0) && !d.puede(CHATS, 0));
        assert_eq!(d.de_pro(), vec![(CHATS.to_string(), None)]);
        d.licencia = Some(licencia(Plan::Prueba, 100, &[]));
        assert!(d.puede(CHATS, 99));
        // Vencida (sin red una semana): vuelve a gratis.
        assert!(!d.puede(CHATS, 100));
        d.licencia = Some(licencia(Plan::Gratis, 100, &[]));
        assert!(!d.puede(CHATS, 0));
        // Bloqueada: como sin licencia.
        let mut l = licencia(Plan::Pro, 100, &[]);
        l.bloqueada = true;
        d.licencia = Some(l);
        assert!(!d.puede(CHATS, 0));
    }

    #[test]
    fn una_regalada_se_ve_y_se_usa_aunque_este_oculta() {
        let mut d = Disponible::nuevo(Edicion::Restringida);
        d.catalogo = Some(catalogo(&[(SINCRONIZAR, Estado::Oculta)]));
        d.licencia = Some(licencia(Plan::Gratis, 100, &[SINCRONIZAR]));
        assert!(d.ve(SINCRONIZAR, 0) && d.puede(SINCRONIZAR, 0));
        assert!(!d.ve(SINCRONIZAR, 200));
    }

    #[test]
    fn una_quitada_a_la_cuenta_no_se_ve_ni_se_usa() {
        let mut d = Disponible::nuevo(Edicion::Restringida);
        d.catalogo = Some(catalogo(&[
            (SINCRONIZAR, Estado::Gratis),
            (TAREAS, Estado::Pro),
        ]));
        let mut l = licencia(Plan::Pro, 100, &[TAREAS]);
        l.quitadas = vec![SINCRONIZAR.into(), TAREAS.into()];
        d.licencia = Some(l);
        // Quitada manda sobre gratis, Pro y regalada; y sigue quitada con
        // la licencia vencida.
        for id in [SINCRONIZAR, TAREAS] {
            assert!(!d.ve(id, 0) && !d.puede(id, 0), "{id}");
            assert!(!d.ve(id, 200), "{id}");
        }
        // Casos negativos: en la edicion completa todo abierto, y lo no
        // quitado sigue como estaba.
        d.edicion = Edicion::Completa;
        assert!(d.ve(SINCRONIZAR, 0) && d.puede(TAREAS, 0));
        d.edicion = Edicion::Restringida;
        d.licencia.as_mut().unwrap().quitadas.clear();
        assert!(d.puede(SINCRONIZAR, 0) && d.puede(TAREAS, 0));
    }

    #[test]
    fn la_edicion_se_lee_del_fichero() {
        assert_eq!(Edicion::de_texto("completa\n"), Some(Edicion::Completa));
        assert_eq!(
            Edicion::de_texto(" Restringida "),
            Some(Edicion::Restringida)
        );
        assert_eq!(Edicion::de_texto("play-store"), None);
        // La del repositorio: «completa» en main, «restringida» en su rama
        // (docs/ramas.md). Las dos se leen.
        assert!(Edicion::de_texto(include_str!("../../../edicion.txt")).is_some());
    }
}
