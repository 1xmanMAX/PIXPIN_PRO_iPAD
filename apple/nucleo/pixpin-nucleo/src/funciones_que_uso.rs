//! **Las funciones que uso** (Windows 0.25.9, `pindesk_store::funciones_que_uso`):
//! que funciones se ven y por que pantalla se entra. Se guarda por equipo en
//! `[funciones_que_uso]` del mismo `pixpinmax.toml` que Windows y solo oculta
//! interfaz: los recordatorios, el horario, la sincronizacion y los atajos
//! siguen funcionando aunque su funcion este apagada.
//!
//! Lo de aqui es puro: el Mac guarda una [`EleccionFunciones`] (las apagadas
//! y el inicio, con los ids estables de Windows y Android) y pregunta con
//! estas funciones que hacer con ella.

use pindesk_store::ajustes;
use pindesk_store::funciones_que_uso::{self as fqu, Eleccion, FuncionesQueUso, Funcion, Inicio, Preset};

use crate::{ErrorNucleo, Nucleo};

/// Lo elegido: las funciones apagadas (por id) y la pantalla de inicio.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EleccionFunciones {
    pub apagadas: Vec<String>,
    pub inicio: String,
}

fn leer(e: &EleccionFunciones) -> Eleccion {
    FuncionesQueUso {
        apagadas: e.apagadas.clone(),
        inicio: e.inicio.clone(),
        inicio_a_chats_hecho: false,
    }
    .eleccion()
}

fn escribir(e: &Eleccion) -> EleccionFunciones {
    let g = FuncionesQueUso::de(e);
    EleccionFunciones {
        apagadas: g.apagadas,
        inicio: g.inicio,
    }
}

/// Los ids de las funciones, en el orden de la pantalla (su titulo es
/// `fqu-f-<id>` y su detalle `fqu-f-<id>-desc`).
#[uniffi::export]
pub fn funciones_todas() -> Vec<String> {
    Funcion::TODAS.iter().map(|f| f.id().to_string()).collect()
}

/// Los atajos de un toque (`fqu-preset-<id>`).
#[uniffi::export]
pub fn funciones_presets() -> Vec<String> {
    Preset::TODOS.iter().map(|p| p.id().to_string()).collect()
}

/// Lo que deja el atajo `preset`; la de fabrica si no se conoce.
#[uniffi::export]
pub fn funciones_de_preset(preset: String) -> EleccionFunciones {
    let e = Preset::TODOS
        .into_iter()
        .find(|p| p.id() == preset)
        .map(Preset::eleccion)
        .unwrap_or_default();
    escribir(&e)
}

/// El atajo que coincide con lo elegido, si alguno.
#[uniffi::export]
pub fn funciones_preset_actual(eleccion: EleccionFunciones) -> Option<String> {
    fqu::preset_de(&leer(&eleccion)).map(|p| p.id().to_string())
}

/// Si la funcion `id` se ve (una que no se conoce, si).
#[uniffi::export]
pub fn funcion_usada(eleccion: EleccionFunciones, id: String) -> bool {
    Funcion::de_id(&id).is_none_or(|f| leer(&eleccion).usa(f))
}

/// Si el mosaico de Funciones `nombre` se ve con lo elegido.
#[uniffi::export]
pub fn funcion_mosaico_visible(eleccion: EleccionFunciones, nombre: String) -> bool {
    fqu::de_mosaico(&nombre).is_none_or(|f| leer(&eleccion).usa(f))
}

/// Si la funcion `id` se puede apagar (nunca se apagan todas).
#[uniffi::export]
pub fn funcion_se_puede_apagar(eleccion: EleccionFunciones, id: String) -> bool {
    Funcion::de_id(&id).is_some_and(|f| leer(&eleccion).se_puede_apagar(f))
}

/// Lo elegido con la funcion `id` encendida o apagada.
#[uniffi::export]
pub fn funciones_con(eleccion: EleccionFunciones, id: String, encendida: bool) -> EleccionFunciones {
    let e = leer(&eleccion);
    match Funcion::de_id(&id) {
        Some(f) => escribir(&e.con(f, encendida)),
        None => escribir(&e),
    }
}

/// Lo elegido entrando por `inicio`.
#[uniffi::export]
pub fn funciones_con_inicio(eleccion: EleccionFunciones, inicio: String) -> EleccionFunciones {
    let e = leer(&eleccion);
    match Inicio::de_id(&inicio) {
        Some(i) => escribir(&e.con_inicio(i)),
        None => escribir(&e),
    }
}

/// Las pantallas por las que se puede entrar (`fqu-inicio-<id>`).
#[uniffi::export]
pub fn funciones_inicios_posibles(eleccion: EleccionFunciones) -> Vec<String> {
    leer(&eleccion)
        .inicios_posibles()
        .into_iter()
        .map(|i| i.id().to_string())
        .collect()
}

/// La pantalla por la que se entra de verdad (si la elegida esta apagada,
/// los chats o Funciones).
#[uniffi::export]
pub fn funciones_inicio_efectivo(eleccion: EleccionFunciones) -> String {
    leer(&eleccion).inicio_efectivo().id().to_string()
}

#[uniffi::export]
impl Nucleo {
    /// Lo guardado en `[funciones_que_uso]` (la de fabrica si no hay
    /// fichero o no se lee).
    pub fn funciones_que_uso(&self) -> EleccionFunciones {
        // Al abrir, el chat (Android 0.285): quien dejo otra pantalla de
        // inicio al probar vuelve una vez a los chats.
        let u = self.ubicacion();
        let mut a = ajustes::cargar(&u).unwrap_or_default();
        if a.funciones_que_uso.volver_una_vez_a_los_chats() {
            let _ = ajustes::guardar_conservando(&u, &a);
        }
        escribir(&a.funciones_que_uso.eleccion())
    }

    /// Guarda lo elegido sin tocar lo demas del fichero.
    pub fn guardar_funciones_que_uso(&self, eleccion: EleccionFunciones) -> Result<(), ErrorNucleo> {
        let u = self.ubicacion();
        let mut a = ajustes::cargar(&u)?;
        a.funciones_que_uso.elegir(&leer(&eleccion));
        ajustes::guardar_conservando(&u, &a)?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn apagar_y_encender_con_ids() {
        let e = funciones_de_preset("todo".into());
        assert_eq!(funciones_preset_actual(e.clone()).as_deref(), Some("todo"));
        let sin = funciones_con(e.clone(), "chats".into(), false);
        assert!(!funcion_usada(sin.clone(), "chats".into()));
        assert!(funcion_usada(sin.clone(), "de-otra-version".into()));
        assert_eq!(funciones_inicio_efectivo(sin.clone()), "funciones");
        let t = funciones_de_preset("tareas".into());
        assert_eq!(funciones_inicio_efectivo(t.clone()), "tareas");
        assert!(!funcion_mosaico_visible(t.clone(), "galeria".into()));
        assert!(funcion_mosaico_visible(t, "tareas".into()));
        assert_eq!(funciones_todas().len(), 12);
    }
}
