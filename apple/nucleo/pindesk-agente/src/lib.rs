//! **El nucleo del agente de la pildora** (Android `agente/`), portable y sin
//! ventanas.
//!
//! Lo que pide el usuario («abre el PDF Presupuesto», «crea una tarea mañana
//! a las 9 llamar a Juan», «borra el chat Prueba») pasa por:
//!
//! 1. [`intenciones`]: lo comun, al instante y sin modelo (Android
//!    `IntencionesRapidas`);
//! 2. [`planificador`]: si no, el modelo con las acciones del [`registro`],
//!    pocas por vuelta, con tope de vueltas, el «Sí / No» de lo que borra y
//!    los fallos dichos (Android `Planificador`, `TurnoEnCurso`);
//! 3. [`ejecutar`]: cada accion, con los nombres resueltos por
//!    [`nombres`] (Android `DocumentosHallados`), se le pide a la [`app`]:
//!    en Windows, por el canal de pedidos, en el hilo principal.
//!
//! **Lo que se le dice al usuario son claves** ([`Dicho`]) de los catalogos
//! de idioma (`crates/pindesk-store/i18n/*/main.ftl`): la app las traduce.
//! Lo que se le dice al modelo va en español, como en el resto del asistente.

pub mod app;
pub mod bitacora;
pub mod busqueda_tolerante;
/// Los conectores (servidores MCP) del agente (Android `751dab1a`).
pub mod conectores;
/// La correccion final de lo oido con el modelo (Android `24ca7223`).
pub mod correccion_de_lo_oido;
pub mod ejecutar;
/// El modo Estudio (Android 0.280-0.282, `agente/estudio/`).
pub mod estudio;
pub mod fonetico;
pub mod intenciones;
pub mod intenciones_de_mas;
pub mod nombres;
/// Las palabras que el usuario le ensena a la voz (Android `24ca7223`).
pub mod palabras_del_usuario;
pub mod planificador;
pub mod registro;
pub mod respuesta_corta;
/// La orden de fondo que siempre acaba, sin preguntas (Android `a5de7b91`).
pub mod sin_preguntas;
pub mod texto;
pub mod senales;
pub mod vista_precisa;
pub mod vocabulario;

pub use app::{
    App, Archivo, Chat, Clase, DeCerca, Imagen, Mirada, Pantalla, Peticion, Seccion, Ventana,
};
pub use ejecutar::{Agente, Hallado, Hecho, Pildora};
pub use planificador::{
    Final, Hecha, Llamada, Mensaje, Modelo, Motivo, Opciones, Paso, Respuesta, Rol,
};
pub use registro::{Bloqueo, Herramienta};

/// **Lo que se le dice al usuario**: una clave del catalogo de idioma y sus
/// variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dicho {
    pub clave: &'static str,
    pub args: Vec<(&'static str, String)>,
}

impl Dicho {
    pub fn solo(clave: &'static str) -> Dicho {
        Dicho {
            clave,
            args: Vec::new(),
        }
    }

    pub fn con(clave: &'static str, args: &[(&'static str, &str)]) -> Dicho {
        Dicho {
            clave,
            args: args.iter().map(|(k, v)| (*k, v.to_string())).collect(),
        }
    }

    /// El valor de una variable.
    pub fn arg(&self, k: &str) -> Option<&str> {
        self.args
            .iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v.as_str())
    }
}

/// **Todas las claves** que puede decir el nucleo (las comprueban las
/// pruebas contra los catalogos de los 14 idiomas).
pub const CLAVES: &[&str] = &[
    "agente-texto",
    "agente-no-pude",
    "agente-apagada-funcion",
    "agente-apagado-manejar",
    "agente-apagada-herramienta",
    "agente-falta-dato",
    "agente-dijo-que-no",
    "agente-abriendo",
    "agente-abriendo-chat",
    "agente-abriendo-ajuste",
    "agente-abriendo-chats",
    "agente-abriendo-guardados",
    "agente-abriendo-asistente",
    "agente-abriendo-tareas",
    "agente-abriendo-horario",
    "agente-abriendo-galeria",
    "agente-abriendo-lecciones",
    "agente-abriendo-timeline",
    "agente-abriendo-buscador",
    "agente-abriendo-sincronizar",
    "agente-abriendo-ajustes",
    "agente-abriendo-grabadora",
    "agente-abriendo-web",
    "agente-varios",
    "agente-no-encuentro-archivo",
    "agente-no-encuentro-chat",
    "agente-no-encuentro-pantalla",
    "agente-no-encuentro-ajuste",
    "agente-no-encuentro-ventana",
    "agente-nada-encontrado",
    "agente-encontrados",
    "agente-nada-hallado",
    "agente-fuera-de-rango",
    "agente-sin-lector",
    "agente-sin-ventanas",
    "agente-cerrada",
    "agente-ventanas",
    "agente-temporizador",
    "agente-sin-modelo",
    "agente-limite",
    "agente-preg-borrar-chat",
    "agente-preg-compartir-chat",
    "agente-preg-borrar-mensaje",
    "agente-preg-mover-mensaje",
    "agente-preg-reenviar",
    "agente-preg-quitar-tarea",
    "agente-preg-borrar-lista",
    "agente-preg-quitar-clase",
    "agente-preg-cerrar-pines",
    "agente-preg-enviar-movil",
    "agente-preg-borrar-captura",
    "agente-preg-conector",
    "agente-preg-conector-borra",
    "agente-preg-conector-no-dice",
    "agente-mirando",
    "agente-estudio-encendido",
    "agente-estudio-apagado",
];
