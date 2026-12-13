//! **«Iniciar sesión» en la barra de titulo del chat** (8-dic-2026, el
//! dueno: «que no entren ya con la cuenta porque no este disponible [...];
//! directamente entrar, y un boton visible»). Como el avatar de la lista de
//! chats de Android 0.278: PinDesk abre siempre directo y entrar es
//! opcional; sin sesion, una pastilla «Iniciar sesión» a la vista abre la
//! ventana de entrar de siempre (Google o el codigo por correo); con sesion,
//! el circulo con la inicial y el nombre lleva a Ajustes › Cuenta.
//!
//! Desde el 9-dic-2026 iba en la fila del buscador y en la barra inferior;
//! desde Android 0.286 (12-dic-2026, el usuario: «el usuario tiene que
//! estar dentro de Ajustes») solo es la cabecera de arriba de los ajustes
//! dentro del chat (`ventana_chat/ajustes_en_el_chat.rs`). Aqui, sin pintar
//! nada: que ensena ([`boton`]) y la letra del circulo ([`inicial`]).

/// Lo que ensena la pastilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boton {
    /// Sin sesion: «Iniciar sesión» (abre la ventana de entrar).
    IniciarSesion,
    /// Esperando al navegador para entrar con Google: lo dice y, pulsada,
    /// vuelve a la ventana de entrar.
    Entrando,
    /// Con sesion: la inicial y el nombre (abre Ajustes › Cuenta).
    Cuenta,
}

/// **Si se ve y que ensena.** Sin servidor en la compilacion
/// (`configurado`: `false`) no hay a donde entrar: no se ve nada, nunca un
/// boton que lleve a «no disponible». Con la sesion dentro, la cuenta; sin
/// ella, «Iniciar sesión» (o que se esta esperando al navegador).
pub fn boton(configurado: bool, con_cuenta: bool, entrando: bool) -> Option<Boton> {
    if !configurado {
        None
    } else if con_cuenta {
        Some(Boton::Cuenta)
    } else if entrando {
        Some(Boton::Entrando)
    } else {
        Some(Boton::IniciarSesion)
    }
}

/// **La letra del circulo** con sesion: la primera letra o cifra del nombre
/// (o del correo), en mayuscula. Sin ninguna, `None` (se pinta el icono de
/// persona).
pub fn inicial(nombre: &str) -> Option<String> {
    nombre
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_servidor_no_hay_boton_nunca() {
        for con in [false, true] {
            for entrando in [false, true] {
                assert_eq!(boton(false, con, entrando), None);
            }
        }
    }

    #[test]
    fn sin_sesion_iniciar_y_con_sesion_la_cuenta() {
        assert_eq!(boton(true, false, false), Some(Boton::IniciarSesion));
        assert_eq!(boton(true, false, true), Some(Boton::Entrando));
        // Con la sesion dentro manda la cuenta, aunque quede algo esperando.
        assert_eq!(boton(true, true, false), Some(Boton::Cuenta));
        assert_eq!(boton(true, true, true), Some(Boton::Cuenta));
    }

    #[test]
    fn la_inicial_del_nombre_o_del_correo() {
        assert_eq!(inicial("ana lópez").as_deref(), Some("A"));
        assert_eq!(inicial("  _álvaro").as_deref(), Some("Á"));
        assert_eq!(inicial("7rios@x.com").as_deref(), Some("7"));
        assert_eq!(inicial(" .-_ "), None);
        assert_eq!(inicial(""), None);
    }
}
