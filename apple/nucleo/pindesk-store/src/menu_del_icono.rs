//! **El menu del clic derecho del icono de la bandeja** (el dueno,
//! 6-dic-2026: «cuando le doy clic derecho aparecen como unas 800 funciones
//! y muchas repetidas que estan en muchas partes; hay que reducirlo a las
//! que no estan en todas partes»).
//!
//! Antes salia del catalogo entero: cada comando con `en_bandeja` mas las
//! ventanas sueltas (unas 35 lineas seguidas). Casi todo eso ya esta en el
//! **panel de la bandeja** (el clic izquierdo, con su buscador de acciones
//! y sus favoritos), en el **menu rapido** (`Ctrl+Alt+Q`), en la ventana de
//! PinDesk o en el menu de cada pin. Aqui queda lo que se busca con el
//! derecho y lo que no tiene otra via facil:
//!
//! - **Capturar** y **Pinear lo copiado** (imagen, archivos o texto; sin
//!   nada copiado, la cajita para escribirlo: `crate::lo_copiado`), con su
//!   atajo a la derecha;
//! - **Abrir PinDesk** y la **Galeria de capturas**;
//! - **Grupos ›** (el dueno, 6-dic-2026: «para abrir los grupos, le de clic
//!   derecho al icono de PinDesk y aparezcan»): cada grupo de trabajo por su
//!   nombre, con ✓ si esta abierto; pulsarlo lo abre entero, o lo cierra si
//!   ya lo estaba. Debajo, «Guardar lo abierto como grupo nuevo…» y
//!   «Administrar grupos…» (el gestor de siempre). Sin grupos, una linea
//!   apagada que dice como se crean (Ctrl+Shift+G) y «Guardar lo abierto…».
//! - **Pines ›** ocultarlos, que dejen pasar el clic (la UNICA vuelta de un
//!   pin que deja pasar el clic: su propio menu ya no se abre), devolver el
//!   ultimo cerrado y cerrarlos todos;
//! - los **grupos ocultos**, si los hay (la unica vuelta de esos pines). Son
//!   otra cosa que los grupos de trabajo: los grupos de color de los pines,
//!   escondidos de un golpe desde su menu; se quedan aparte;
//! - **Silenciar los atajos** (con la marca puesta mientras lo estan) y
//!   **Ajustes**;
//! - **Salir**, aparte.
//!
//! **Mientras se graba una clase o reunion** (Android `fc573ad9`, la
//! notificacion en vivo con «Pausa / Marcar / Terminar»), arriba del todo y
//! apartado por una raya: «● Grabando: ver la barra» (la trae delante),
//! «★ Marcar el momento» y «Terminar y guardar». En el PC no hay
//! notificacion que siga ahi con botones: el icono dice «Grabando…» y este
//! menu es su mando.
//!
//! Un solo nivel de submenu. Lo que sale y en que orden es PURO y esta
//! probado aqui; montarlo con Win32 es cosa de `pindesk_shell::bandeja`, y
//! los numeros de cada entrada los pone la aplicacion, salvo los de los
//! grupos de trabajo ([`id_de_grupo`]), que salen de su posicion.
//!
//! **Cuantas lineas:** [`cuantas_acciones`] cuenta las fijas (unas trece);
//! los nombres de los grupos no cuentan, son la lista del usuario y van en
//! su submenu, con tope ([`GRUPOS_EN_EL_MENU`]).

use crate::comandos::Comando;

/// Lo que hace una entrada. Las que no son comandos del catalogo tienen sus
/// numeros en la aplicacion (`ID_GALERIA_CAPTURAS`, `ID_GRUPOS_VENTANAS`,
/// `ID_GUARDAR_GRUPO_NUEVO`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    Comando(Comando),
    Galeria,
    /// «Administrar grupos…»: el gestor de los grupos de trabajo.
    GruposVentanas,
    /// «Guardar lo abierto como grupo nuevo…».
    GuardarGrupoNuevo,
    /// **Mientras se graba**: traer la barra de la grabacion delante.
    GrabacionDelante,
    /// ★ en el minuto de ahora de la grabacion.
    MarcarMomento,
    /// Terminar la grabacion y guardarla.
    TerminarGrabacion,
}

/// El primer numero de los grupos de trabajo en el menu: el grupo `i` es
/// `ID_PRIMER_GRUPO + i`. Entre los de la bandeja (900–919) y las regiones
/// guardadas (`crate::regiones::PRIMER_ID`, 1000); los comandos son
/// pequenos y los grupos ocultos van de 200 a 900.
pub const ID_PRIMER_GRUPO: u32 = 930;
/// Cuantos grupos caben en el submenu; los demas, en «Administrar grupos…».
pub const GRUPOS_EN_EL_MENU: usize = 60;

// Los de la bandeja acaban en el 919 y los grupos ocultos en el 900; las
// regiones empiezan en el 1000.
const _: () = assert!(
    ID_PRIMER_GRUPO > 919
        && ID_PRIMER_GRUPO + GRUPOS_EN_EL_MENU as u32 <= crate::regiones::PRIMER_ID
);

/// El numero del grupo `i` en el menu, si cabe.
pub fn id_de_grupo(i: usize) -> Option<u32> {
    (i < GRUPOS_EN_EL_MENU).then(|| ID_PRIMER_GRUPO + i as u32)
}

/// La posicion del grupo de un numero del menu, si es de un grupo.
pub fn grupo_de_id(id: u32) -> Option<usize> {
    let i = id.checked_sub(ID_PRIMER_GRUPO)? as usize;
    (i < GRUPOS_EN_EL_MENU).then_some(i)
}

/// Una linea del menu, ya decidida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entrada {
    Accion {
        destino: Destino,
        /// Con la marca de «esto esta encendido».
        marcada: bool,
    },
    Raya,
    /// Un submenu (un nivel, nunca mas).
    Submenu {
        clave_titulo: &'static str,
        hijas: Vec<Entrada>,
    },
    /// Aqui va el submenu de los grupos ocultos (lo monta la bandeja con lo
    /// que haya al abrir el menu; sin grupos ocultos no sale).
    GruposOcultos,
    /// Aqui van los grupos de trabajo, uno por linea (los pone la bandeja
    /// con lo que haya al abrir el menu: nombre, ✓ si esta abierto).
    ListaDeGrupos,
    /// La linea apagada de «aun no hay grupos».
    SinGrupos,
}

/// Lo que el menu necesita saber de como estan las cosas al abrirlo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Estado {
    /// Los atajos globales estan silenciados.
    pub atajos_silenciados: bool,
    /// Los pines estan ocultos.
    pub pines_ocultos: bool,
    /// Algun pin deja pasar el clic.
    pub pines_pasantes: bool,
    /// Hay algun grupo de pines oculto.
    pub con_grupos_ocultos: bool,
    /// Hay algun grupo de trabajo guardado.
    pub con_grupos: bool,
    /// Se esta grabando una clase o reunion: sus mandos, arriba.
    pub grabando: bool,
}

/// Lo que ya NO sale en el menu del clic derecho, y donde esta: para la
/// documentacion y para la prueba de que nada se queda sin camino.
pub const FUERA_DEL_MENU: &[(Comando, &str)] = &[
    (Comando::CapturarYAnotar, "panel de la bandeja (buscador)"),
    (Comando::GrabarGif, "panel de la bandeja (Capturar › GIF)"),
    (Comando::PinearEnVivo, "panel de la bandeja (favoritos)"),
    (Comando::Anotar, "panel de la bandeja (favoritos)"),
    (Comando::AnotarCongelada, "panel de la bandeja (buscador)"),
    (Comando::PinearSeleccion, "menu del Explorador y buscador"),
    (
        Comando::CapturarConRetardo,
        "panel de la bandeja (Capturar › Retardo)",
    ),
    (
        Comando::CopiarTexto,
        "panel de la bandeja (Capturar › Texto)",
    ),
    (Comando::Sincronizar, "panel de la bandeja (arriba)"),
    (Comando::Buscar, "panel de la bandeja y ventana de PinDesk"),
    (Comando::GrabarClase, "menu rapido (Ctrl+Alt+Q)"),
    (Comando::EnviarAPixAgent, "panel de la bandeja (buscador)"),
    (Comando::AgenteGlobal, "panel de la bandeja (buscador)"),
    (
        Comando::BuscarCapturas,
        "Ctrl+Alt+G y panel de la bandeja (buscador)",
    ),
    (
        Comando::BandejaTemporal,
        "Ctrl+Alt+B, la barra de los visores y panel de la bandeja (buscador)",
    ),
];

fn accion(destino: Destino) -> Entrada {
    Entrada::Accion {
        destino,
        marcada: false,
    }
}

fn marcada(destino: Destino, si: bool) -> Entrada {
    Entrada::Accion {
        destino,
        marcada: si,
    }
}

/// **Las entradas del menu**, en su orden. `ve` dice si una entrada existe
/// en esta edicion (lo oculto en el catalogo no sale); las rayas que se
/// quedan sin nada entre ellas se quitan.
pub fn entradas(estado: Estado, ve: impl Fn(Destino) -> bool) -> Vec<Entrada> {
    use Destino as D;
    let pines: Vec<Entrada> = [
        marcada(D::Comando(Comando::AlternarPines), estado.pines_ocultos),
        marcada(
            D::Comando(Comando::AlternarPasoDeClics),
            estado.pines_pasantes,
        ),
        accion(D::Comando(Comando::RestaurarUltimoPin)),
        accion(D::Comando(Comando::CerrarTodosLosPines)),
    ]
    .into_iter()
    .filter(|e| visible(e, &ve))
    .collect();

    let mut v = Vec::new();
    if estado.grabando {
        v.extend([
            accion(D::GrabacionDelante),
            accion(D::MarcarMomento),
            accion(D::TerminarGrabacion),
            Entrada::Raya,
        ]);
    }
    v.extend([
        accion(D::Comando(Comando::CapturarRegion)),
        accion(D::Comando(Comando::PinearPortapapeles)),
        Entrada::Raya,
        accion(D::Comando(Comando::AbrirChat)),
        accion(D::Galeria),
    ]);
    if ve(D::GruposVentanas) {
        let hijas = if estado.con_grupos {
            vec![
                Entrada::ListaDeGrupos,
                Entrada::Raya,
                accion(D::GuardarGrupoNuevo),
                accion(D::GruposVentanas),
            ]
        } else {
            vec![Entrada::SinGrupos, accion(D::GuardarGrupoNuevo)]
        };
        v.push(Entrada::Submenu {
            clave_titulo: "bandeja-menu-grupos",
            hijas,
        });
    }
    v.push(Entrada::Raya);
    if !pines.is_empty() {
        v.push(Entrada::Submenu {
            clave_titulo: "bandeja-menu-pines",
            hijas: pines,
        });
    }
    if estado.con_grupos_ocultos {
        v.push(Entrada::GruposOcultos);
    }
    v.push(marcada(
        D::Comando(Comando::SilenciarAtajos),
        estado.atajos_silenciados,
    ));
    v.push(accion(D::Comando(Comando::AbrirAjustes)));
    v.push(Entrada::Raya);
    v.push(accion(D::Comando(Comando::Salir)));

    let mut v: Vec<Entrada> = v.into_iter().filter(|e| visible(e, &ve)).collect();
    sin_rayas_de_sobra(&mut v);
    v
}

fn visible(e: &Entrada, ve: &impl Fn(Destino) -> bool) -> bool {
    match e {
        // Salir siempre: sin el no se puede cerrar.
        Entrada::Accion {
            destino: Destino::Comando(Comando::Salir),
            ..
        } => true,
        Entrada::Accion { destino, .. } => ve(*destino),
        _ => true,
    }
}

/// Sin rayas al principio, al final ni dos seguidas.
fn sin_rayas_de_sobra(v: &mut Vec<Entrada>) {
    let mut limpio: Vec<Entrada> = Vec::with_capacity(v.len());
    for e in v.drain(..) {
        if e == Entrada::Raya && matches!(limpio.last(), None | Some(Entrada::Raya)) {
            continue;
        }
        limpio.push(e);
    }
    while limpio.last() == Some(&Entrada::Raya) {
        limpio.pop();
    }
    *v = limpio;
}

/// La clave del catalogo de idiomas con el titulo de una entrada. Las
/// cortas del panel de la bandeja donde las hay: es el mismo sitio.
pub fn clave_titulo(destino: Destino) -> &'static str {
    match destino {
        Destino::Comando(Comando::CapturarRegion) => "bandeja2-capturar",
        Destino::Comando(Comando::AbrirChat) => "bandeja2-abrir-pindesk",
        Destino::Comando(Comando::AlternarPines) => "bandeja2-ocultar-pines",
        Destino::Comando(Comando::AlternarPasoDeClics) => "bandeja2-paso-clic",
        Destino::Comando(Comando::SilenciarAtajos) => "bandeja2-silenciar",
        Destino::Comando(c) => c.descriptor().clave_titulo,
        Destino::Galeria => "bandeja2-galeria",
        Destino::GruposVentanas => "bandeja-grupos-administrar",
        Destino::GuardarGrupoNuevo => "bandeja-grupos-guardar-nuevo",
        Destino::GrabacionDelante => "bandeja-menu-clase-ver",
        Destino::MarcarMomento => "bandeja-menu-clase-marcar",
        Destino::TerminarGrabacion => "bandeja-menu-clase-terminar",
    }
}

/// Cuantas acciones tiene el menu, submenus incluidos.
pub fn cuantas_acciones(v: &[Entrada]) -> usize {
    v.iter()
        .map(|e| match e {
            Entrada::Accion { .. } => 1,
            Entrada::Submenu { hijas, .. } => cuantas_acciones(hijas),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn todo(_: Destino) -> bool {
        true
    }

    fn destinos(v: &[Entrada]) -> Vec<Destino> {
        let mut r = Vec::new();
        for e in v {
            match e {
                Entrada::Accion { destino, .. } => r.push(*destino),
                Entrada::Submenu { hijas, .. } => r.extend(destinos(hijas)),
                _ => {}
            }
        }
        r
    }

    #[test]
    fn el_menu_es_corto_y_lleva_lo_que_pidio_el_dueno() {
        let v = entradas(
            Estado {
                con_grupos: true,
                ..Default::default()
            },
            todo,
        );
        // Antes eran unas 35; ahora cabe de un vistazo (los nombres de los
        // grupos no cuentan: son la lista del usuario, en su submenu).
        assert!(cuantas_acciones(&v) <= 13, "{}", cuantas_acciones(&v));
        let d = destinos(&v);
        for esperado in [
            Destino::Comando(Comando::CapturarRegion),
            Destino::Comando(Comando::PinearPortapapeles),
            Destino::Comando(Comando::AbrirChat),
            Destino::Galeria,
            Destino::GuardarGrupoNuevo,
            Destino::GruposVentanas,
            Destino::Comando(Comando::SilenciarAtajos),
            Destino::Comando(Comando::AbrirAjustes),
            Destino::Comando(Comando::Salir),
        ] {
            assert!(d.contains(&esperado), "{esperado:?}");
        }
        // Capturar va primero y Salir el ultimo, tras una raya.
        assert_eq!(d.first(), Some(&Destino::Comando(Comando::CapturarRegion)));
        assert_eq!(v.last(), Some(&accion(Destino::Comando(Comando::Salir))));
        assert_eq!(v[v.len() - 2], Entrada::Raya);
    }

    fn submenu_de_grupos(v: &[Entrada]) -> Option<&Vec<Entrada>> {
        v.iter().find_map(|e| match e {
            Entrada::Submenu {
                clave_titulo: "bandeja-menu-grupos",
                hijas,
            } => Some(hijas),
            _ => None,
        })
    }

    #[test]
    fn los_grupos_salen_en_su_submenu_con_guardar_y_administrar() {
        let con = entradas(
            Estado {
                con_grupos: true,
                ..Default::default()
            },
            todo,
        );
        let hijas = submenu_de_grupos(&con).expect("sin submenu de grupos");
        assert_eq!(
            hijas,
            &vec![
                Entrada::ListaDeGrupos,
                Entrada::Raya,
                accion(Destino::GuardarGrupoNuevo),
                accion(Destino::GruposVentanas),
            ]
        );
        // Sin grupos: la linea apagada que dice como se crean y guardar lo
        // abierto. Caso negativo: ni la lista ni el gestor vacio.
        let sin = entradas(Estado::default(), todo);
        let hijas = submenu_de_grupos(&sin).expect("sin submenu de grupos");
        assert_eq!(
            hijas,
            &vec![Entrada::SinGrupos, accion(Destino::GuardarGrupoNuevo)]
        );
        // La entrada suelta de antes ya no esta fuera del submenu.
        assert!(!sin.contains(&accion(Destino::GruposVentanas)));
    }

    #[test]
    fn cada_grupo_tiene_su_numero_y_no_pisa_a_nadie() {
        assert_eq!(id_de_grupo(0), Some(ID_PRIMER_GRUPO));
        assert_eq!(grupo_de_id(ID_PRIMER_GRUPO + 4), Some(4));
        let ultimo = id_de_grupo(GRUPOS_EN_EL_MENU - 1).unwrap();
        assert!(ultimo < crate::regiones::PRIMER_ID, "pisa las regiones");
        for c in crate::comandos::CATALOGO {
            assert_eq!(grupo_de_id(c.comando.id()), None, "{:?}", c.comando);
        }
        // Casos negativos: fuera del tramo no es ningun grupo.
        assert_eq!(id_de_grupo(GRUPOS_EN_EL_MENU), None);
        assert_eq!(grupo_de_id(ID_PRIMER_GRUPO - 1), None);
        assert_eq!(grupo_de_id(ultimo + 1), None);
    }

    #[test]
    fn cada_entrada_sale_una_vez_y_lo_quitado_no_sale() {
        let v = entradas(Estado::default(), todo);
        let d = destinos(&v);
        for x in &d {
            assert_eq!(d.iter().filter(|y| *y == x).count(), 1, "{x:?}");
        }
        for (c, donde) in FUERA_DEL_MENU {
            assert!(!d.contains(&Destino::Comando(*c)), "{c:?} esta en {donde}");
            assert!(!donde.is_empty());
        }
    }

    #[test]
    fn los_submenus_tienen_un_solo_nivel() {
        let v = entradas(
            Estado {
                con_grupos_ocultos: true,
                ..Default::default()
            },
            todo,
        );
        for e in &v {
            if let Entrada::Submenu { hijas, .. } = e {
                assert!(!hijas.is_empty());
                assert!(
                    hijas.iter().all(|h| !matches!(h, Entrada::Submenu { .. })),
                    "un submenu dentro de otro"
                );
            }
        }
        assert!(v.contains(&Entrada::GruposOcultos));
        // Caso negativo: sin grupos ocultos no sale su submenu.
        let sin = entradas(Estado::default(), todo);
        assert!(!sin.contains(&Entrada::GruposOcultos));
    }

    #[test]
    fn la_vuelta_del_paso_de_clics_esta_siempre_y_marcada_cuando_toca() {
        let pasantes = entradas(
            Estado {
                pines_pasantes: true,
                atajos_silenciados: true,
                ..Default::default()
            },
            todo,
        );
        let Some(Entrada::Submenu { hijas, .. }) = pasantes.iter().find(|e| {
            matches!(
                e,
                Entrada::Submenu {
                    clave_titulo: "bandeja-menu-pines",
                    ..
                }
            )
        }) else {
            panic!("sin submenu de pines");
        };
        assert!(hijas.contains(&marcada(
            Destino::Comando(Comando::AlternarPasoDeClics),
            true
        )));
        assert!(pasantes.contains(&marcada(Destino::Comando(Comando::SilenciarAtajos), true)));
        // Y sin pines pasantes, sin la marca.
        let no = entradas(Estado::default(), todo);
        assert!(destinos(&no).contains(&Destino::Comando(Comando::AlternarPasoDeClics)));
        assert!(!no.contains(&marcada(Destino::Comando(Comando::SilenciarAtajos), true)));
    }

    #[test]
    fn lo_oculto_en_la_edicion_no_sale_ni_deja_rayas_sueltas() {
        // Una edicion sin galeria, grupos ni chat.
        let v = entradas(Estado::default(), |d| {
            !matches!(
                d,
                Destino::Galeria | Destino::GruposVentanas | Destino::Comando(Comando::AbrirChat)
            )
        });
        let d = destinos(&v);
        assert!(!d.contains(&Destino::Galeria));
        assert!(submenu_de_grupos(&v).is_none(), "sin grupos en la edicion");
        for par in v.windows(2) {
            assert!(!(par[0] == Entrada::Raya && par[1] == Entrada::Raya));
        }
        assert_ne!(v.first(), Some(&Entrada::Raya));
        // Salir sale aunque la edicion no lo «vea».
        let solo = entradas(Estado::default(), |_| false);
        assert_eq!(destinos(&solo), vec![Destino::Comando(Comando::Salir)]);
    }

    #[test]
    fn grabando_sus_mandos_van_arriba_y_sin_grabar_no_salen() {
        let v = entradas(
            Estado {
                grabando: true,
                ..Default::default()
            },
            todo,
        );
        assert_eq!(
            &v[..4],
            &[
                accion(Destino::GrabacionDelante),
                accion(Destino::MarcarMomento),
                accion(Destino::TerminarGrabacion),
                Entrada::Raya,
            ]
        );
        // Lo de siempre sigue debajo, y Salir el ultimo.
        assert_eq!(v[4], accion(Destino::Comando(Comando::CapturarRegion)));
        assert_eq!(v.last(), Some(&accion(Destino::Comando(Comando::Salir))));
        // Caso negativo: sin grabar, ninguno.
        let d = destinos(&entradas(Estado::default(), todo));
        for x in [
            Destino::GrabacionDelante,
            Destino::MarcarMomento,
            Destino::TerminarGrabacion,
        ] {
            assert!(!d.contains(&x), "{x:?}");
        }
    }

    #[test]
    fn cada_entrada_tiene_titulo() {
        let grabando = Estado {
            grabando: true,
            ..Default::default()
        };
        for d in destinos(&entradas(grabando, todo)) {
            assert!(!clave_titulo(d).is_empty(), "{d:?}");
        }
    }
}
