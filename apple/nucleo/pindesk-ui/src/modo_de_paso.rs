//! **Lo que llega de fuera a PinDesk** (Android 0.254, `ModoDePaso.kt`):
//! tocarlo no es compartirlo.
//!
//! - **«Abrir con» PinDesk** (doble clic en el Explorador, «Abrir con», la
//!   linea de mandatos): se abre **de paso** en su visor, sin importarlo ni
//!   guardarlo ([`que_hacer_con_lo_tocado`]). Lo que PinDesk no sabe ver, o un
//!   paquete de proyecto (que no se mira sin importarlo), sale en un aviso
//!   corto ([`opciones_sin_visor`]): «Abrir con otra aplicación», «Guardar en
//!   un chat…» y, para un paquete, «Importar como proyecto nuevo», que es lo
//!   unico que importa. Antes un `.pindesk` tocado se importaba sin preguntar.
//! - **Compartir a PinDesk** (el panel Compartir de Windows): siempre la hoja
//!   de opciones ([`opciones_al_compartir`]), con «Abrir en PinDesk» la
//!   primera si PinDesk lo ve. Antes iba derecho a «Mensajes guardados».
//!
//! Aqui solo lo que se decide, sin ventanas: lo que el PC sabe ver (los
//! visores, el registro de Windows) lo dice quien pregunta.

/// Lo que se hace con un archivo tocado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tocado {
    /// Se abre de paso en su visor.
    DePaso,
    /// El aviso corto de [`opciones_sin_visor`].
    SinVisor,
}

/// **Lo que se hace con un archivo tocado**: de paso si PinDesk lo ve
/// (`se_ve`) y no es un paquete de proyecto (`es_paquete`); si no, el aviso.
pub fn que_hacer_con_lo_tocado(se_ve: bool, es_paquete: bool) -> Tocado {
    if se_ve && !es_paquete {
        Tocado::DePaso
    } else {
        Tocado::SinVisor
    }
}

/// Lo que ofrece el aviso de un archivo tocado que PinDesk no ve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinVisor {
    AbrirConOtra,
    Guardar,
    ImportarProyecto,
}

/// **Las opciones del aviso**, en su orden: siempre otra aplicacion; guardar
/// en un chat si se ven los chats (`con_chats`, el catalogo de la edicion
/// restringida); y un paquete de proyecto, importarlo, tambien con los chats.
/// Nada de Wi-Fi ni de pines: eso es de compartir.
pub fn opciones_sin_visor(es_paquete: bool, con_chats: bool) -> Vec<SinVisor> {
    let mut v = vec![SinVisor::AbrirConOtra];
    if con_chats {
        v.push(SinVisor::Guardar);
    }
    if con_chats && es_paquete {
        v.push(SinVisor::ImportarProyecto);
    }
    v
}

/// Las opciones de la hoja de lo compartido a PinDesk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlCompartir {
    /// «Abrir en PinDesk»: de paso, sin guardar.
    Abrir,
    /// «Importar como proyecto nuevo» (un paquete `.pindesk`).
    ProyectoNuevo,
    /// «Guardar en Mensajes guardados».
    GuardarGeneral,
    /// «Guardar en un chat…».
    GuardarEnChat,
    /// «Enviar por Wi-Fi».
    Wifi,
    /// «Abrir con otra aplicación».
    OtraApp,
    /// «Sacarlo como pin».
    Pin,
    /// «Como tarea» (Android 0.280, 9-dic-2026): una tarea del Inbox con lo
    /// compartido como adjuntos.
    Tarea,
    /// «Añadir a una base de datos» (Mesa v3, Android 0.288).
    AUnaBase,
}

/// Lo que hay que saber de lo compartido para [`opciones_al_compartir`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Compartido {
    /// Si hay Mesa y lo compartido se enlaza (archivos o un enlace suelto).
    pub con_bases: bool,
    /// Cuantos archivos (0: solo texto).
    pub archivos: usize,
    /// Si es uno solo y PinDesk lo ve.
    pub se_ve_el_unico: bool,
    /// Si es uno solo y es un paquete de proyecto.
    pub es_paquete: bool,
    /// Lo que deja ver el catalogo (la edicion restringida).
    pub con_chats: bool,
    /// Si hay algun chat ademas de «Mensajes guardados».
    pub hay_chats: bool,
    pub con_sincro: bool,
    pub con_pines: bool,
    /// Con Tareas en el catalogo: «Como tarea».
    pub con_tareas: bool,
}

/// **Las opciones de la hoja de compartir a PinDesk**, en su orden. Cada
/// una solo con su funcion en el catalogo y si tiene sentido: abrir, si es
/// uno solo que PinDesk ve; un proyecto nuevo, si es un paquete; un chat, si
/// hay alguno; Wi-Fi, con archivos; otra aplicacion, con uno solo; un pin,
/// con archivos (los pines son de archivos).
pub fn opciones_al_compartir(c: Compartido) -> Vec<AlCompartir> {
    let mut v = Vec::new();
    let uno = c.archivos == 1;
    if uno && c.se_ve_el_unico && !c.es_paquete {
        v.push(AlCompartir::Abrir);
    }
    if c.con_chats && uno && c.es_paquete {
        v.push(AlCompartir::ProyectoNuevo);
    }
    if c.con_chats {
        v.push(AlCompartir::GuardarGeneral);
    }
    if c.con_chats && c.hay_chats {
        v.push(AlCompartir::GuardarEnChat);
    }
    if c.archivos > 0 && c.con_sincro {
        v.push(AlCompartir::Wifi);
    }
    if uno {
        v.push(AlCompartir::OtraApp);
    }
    if c.archivos > 0 && c.con_pines {
        v.push(AlCompartir::Pin);
    }
    // Al final, para no mover las de siempre (como en Android).
    if c.con_tareas {
        v.push(AlCompartir::Tarea);
    }
    if c.con_bases {
        v.push(AlCompartir::AUnaBase);
    }
    v
}

#[cfg(test)]
mod pruebas {
    //! Las de `ModoDePasoTest` y `AbrirConPinDeskTest` de Android que no son
    //! de Android.
    use super::*;

    fn todo() -> Compartido {
        Compartido {
            con_bases: false,
            archivos: 1,
            se_ve_el_unico: true,
            es_paquete: false,
            con_chats: true,
            hay_chats: true,
            con_sincro: true,
            con_pines: true,
            con_tareas: false,
        }
    }

    #[test]
    fn un_archivo_tocado_que_se_ve_se_abre_de_paso_y_un_paquete_no_se_importa_solo() {
        assert_eq!(que_hacer_con_lo_tocado(true, false), Tocado::DePaso);
        assert_eq!(que_hacer_con_lo_tocado(false, false), Tocado::SinVisor);
        // Un paquete no se mira sin importarlo: el aviso, que pregunta.
        assert_eq!(que_hacer_con_lo_tocado(true, true), Tocado::SinVisor);
    }

    #[test]
    fn el_aviso_sin_visor_ofrece_otra_app_guardar_e_importar_el_paquete() {
        use SinVisor::*;
        assert_eq!(opciones_sin_visor(false, true), vec![AbrirConOtra, Guardar]);
        assert_eq!(
            opciones_sin_visor(true, true),
            vec![AbrirConOtra, Guardar, ImportarProyecto]
        );
        // Sin chats (edicion restringida): solo otra aplicacion.
        assert_eq!(opciones_sin_visor(true, false), vec![AbrirConOtra]);
    }

    #[test]
    fn un_pdf_compartido_ensena_la_hoja_con_abrir_primero() {
        use AlCompartir::*;
        assert_eq!(
            opciones_al_compartir(todo()),
            vec![Abrir, GuardarGeneral, GuardarEnChat, Wifi, OtraApp, Pin]
        );
    }

    #[test]
    fn un_paquete_compartido_no_se_abre_ni_se_importa_solo() {
        use AlCompartir::*;
        let c = Compartido {
            es_paquete: true,
            ..todo()
        };
        let o = opciones_al_compartir(c);
        assert_eq!(o.first(), Some(&ProyectoNuevo));
        assert!(!o.contains(&Abrir));
    }

    #[test]
    fn varios_o_solo_texto_no_se_abren_ni_van_a_otra_app() {
        use AlCompartir::*;
        let varios = opciones_al_compartir(Compartido {
            archivos: 3,
            ..todo()
        });
        assert_eq!(varios, vec![GuardarGeneral, GuardarEnChat, Wifi, Pin]);
        let texto = opciones_al_compartir(Compartido {
            archivos: 0,
            se_ve_el_unico: false,
            ..todo()
        });
        assert_eq!(texto, vec![GuardarGeneral, GuardarEnChat]);
    }

    #[test]
    fn a_una_base_va_la_ultima_y_solo_si_se_enlaza() {
        let c = Compartido {
            con_bases: true,
            con_tareas: true,
            ..todo()
        };
        assert_eq!(
            opciones_al_compartir(c).last(),
            Some(&AlCompartir::AUnaBase)
        );
        assert!(!opciones_al_compartir(todo()).contains(&AlCompartir::AUnaBase));
    }

    #[test]
    fn cada_opcion_solo_con_su_funcion_en_el_catalogo() {
        use AlCompartir::*;
        let c = Compartido {
            con_chats: false,
            con_sincro: false,
            con_pines: false,
            ..todo()
        };
        assert_eq!(opciones_al_compartir(c), vec![Abrir, OtraApp]);
        // Sin otros chats: solo «Mensajes guardados».
        let c = Compartido {
            hay_chats: false,
            ..todo()
        };
        assert!(!opciones_al_compartir(c).contains(&GuardarEnChat));
    }

    #[test]
    fn como_tarea_va_al_final_con_texto_o_archivos_y_solo_con_tareas() {
        use AlCompartir::*;
        let c = Compartido {
            con_tareas: true,
            ..todo()
        };
        assert_eq!(
            opciones_al_compartir(c),
            vec![
                Abrir,
                GuardarGeneral,
                GuardarEnChat,
                Wifi,
                OtraApp,
                Pin,
                Tarea
            ]
        );
        // Un texto solo tambien es una tarea.
        let texto = opciones_al_compartir(Compartido {
            archivos: 0,
            con_tareas: true,
            ..todo()
        });
        assert_eq!(texto.last(), Some(&Tarea));
        assert!(!opciones_al_compartir(todo()).contains(&Tarea));
    }
}
