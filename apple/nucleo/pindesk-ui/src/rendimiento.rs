//! **Las optimizaciones con nombre y el aviso «va lento»** (Android v0.200,
//! `Optimizaciones.kt` y `ReglasDelAviso.kt`; el usuario: «que la app
//! detecte lag y diga "notamos lag, podemos optimizar", muestre las
//! optimizaciones, el usuario elija cuales aplicar y la app recomiende
//! cuales; y que este en Ajustes tambien»).
//!
//! Cada optimizacion es una bandera de [`crate::ahorro`] con su nombre, lo
//! que cuesta a la vista y donde se nota. Ajustes → General → Rendimiento
//! las lista con *Automatica*, *Activada* o *Desactivada*; el boton
//! «Recomendado para este equipo» pone las de [`recomendadas`]. Cuando el
//! chat o un visor va a saltos un rato ([`pindesk_sistema::ritmo::DetectorDeLentitud`])
//! y [`puede_avisar`] lo deja, sale «Notamos que va lento» con el camino a
//! esos ajustes.
//!
//! Sin Windows: se prueba en cualquier sistema.

use crate::ahorro::Ahorro;

/// Donde se mira si va lento: cada uno con sus optimizaciones y su propio
/// «no volver a preguntar».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Visor {
    /// El chat (la lista, el historial, el fondo).
    Chat,
    /// Los visores de documentos, planos y modelos.
    Documentos,
}

impl Visor {
    pub const TODOS: [Visor; 2] = [Visor::Chat, Visor::Documentos];

    /// Su nombre en el fichero de lo recordado.
    pub fn clave(self) -> &'static str {
        match self {
            Visor::Chat => "chat",
            Visor::Documentos => "documentos",
        }
    }
}

/// **Una optimizacion con nombre**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Optimizacion {
    /// Su id (la clave de su texto, `rend-o-<id>`, y su campo del fichero de
    /// ajustes): no cambiarlo.
    pub id: &'static str,
    pub bandera: Ahorro,
    /// Cuanto se nota: 1 apenas, 2 se nota moviendose, 3 siempre. Lo
    /// recomendado empieza por lo que menos.
    pub coste: u8,
    pub visores: &'static [Visor],
}

/// **Las optimizaciones, de la que menos se nota a la que mas**.
pub const OPTIMIZACIONES: [Optimizacion; 8] = [
    Optimizacion {
        id: "animaciones",
        bandera: Ahorro::ANIMACIONES,
        coste: 1,
        visores: &[Visor::Chat],
    },
    Optimizacion {
        id: "efectos",
        bandera: Ahorro::EFECTOS,
        coste: 1,
        visores: &[Visor::Chat, Visor::Documentos],
    },
    Optimizacion {
        id: "fondo",
        bandera: Ahorro::FONDO_VIVO,
        coste: 1,
        visores: &[Visor::Chat],
    },
    Optimizacion {
        id: "precarga",
        bandera: Ahorro::PRECARGA,
        coste: 1,
        visores: &[Visor::Chat, Visor::Documentos],
    },
    Optimizacion {
        id: "rueda",
        bandera: Ahorro::RUEDA_SUAVE,
        coste: 2,
        visores: &[Visor::Chat],
    },
    Optimizacion {
        id: "detalle",
        bandera: Ahorro::DETALLE,
        coste: 2,
        visores: &[Visor::Documentos],
    },
    // «PDF: dibujo ligero» (Android `44f5afd6`, `PDF_LIGERO`): la imagen de
    // Windows en vez del motor propio; al ampliar se ve menos nitido.
    Optimizacion {
        id: "pdf-ligero",
        bandera: Ahorro::PDF_LIGERO,
        coste: 2,
        visores: &[Visor::Documentos],
    },
    Optimizacion {
        id: "imagenes",
        bandera: Ahorro::IMAGENES,
        coste: 3,
        visores: &[Visor::Documentos, Visor::Chat],
    },
];

/// La gama del equipo, como la cuenta `pindesk_nivel::gama`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gama {
    Alta,
    Media,
    Baja,
}

static GAMA: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// **La gama del equipo**, para quien pinta (Android v0.200,
/// `CalidadDelPlano.politica`: la capa de los planos y del 3D decide con
/// ella que aligera al moverse; con [`crate::ahorro::eleccion`] de
/// [`Ahorro::DETALLE`], lo que el usuario forzo). La fija la app al
/// arrancar; sin fijar, media.
pub fn fijar_gama(g: Gama) {
    let b = match g {
        Gama::Alta => 0,
        Gama::Media => 1,
        Gama::Baja => 2,
    };
    GAMA.store(b, std::sync::atomic::Ordering::SeqCst);
}

/// La gama fijada (ver [`fijar_gama`]).
pub fn gama() -> Gama {
    match GAMA.load(std::sync::atomic::Ordering::SeqCst) {
        0 => Gama::Alta,
        2 => Gama::Baja,
        _ => Gama::Media,
    }
}

/// **Hasta que coste se recomienda** segun lo lento que va (`gravedad`: lo
/// que dura un fotograma de media entre lo que deberia; 1 es ir bien).
pub fn coste_aceptable(gravedad: f32) -> u8 {
    if gravedad < 1.6 {
        1
    } else if gravedad < 2.4 {
        2
    } else {
        3
    }
}

/// **«Recomendado para este equipo»**: lo que conviene tener activado. Lo
/// que su gama ya pone sola (`automatico`); en la media, ademas, menos
/// detalle al moverse; en la baja, todo lo de coste 1 y 2; y en cada visor
/// donde se noto lentitud (`lentitudes`, la peor gravedad apuntada), lo que
/// cabe en [`coste_aceptable`] (al menos la mas barata).
pub fn recomendadas(gama: Gama, automatico: Ahorro, lentitudes: &[(Visor, f32)]) -> Ahorro {
    let mut r = automatico;
    match gama {
        Gama::Alta => {}
        Gama::Media => r = r.con(Ahorro::DETALLE),
        Gama::Baja => {
            for o in OPTIMIZACIONES.iter().filter(|o| o.coste <= 2) {
                r = r.con(o.bandera);
            }
        }
    }
    for (visor, gravedad) in lentitudes {
        if *gravedad <= 1.0 {
            continue;
        }
        let tope = coste_aceptable(*gravedad);
        let del_visor: Vec<&Optimizacion> = OPTIMIZACIONES
            .iter()
            .filter(|o| o.visores.contains(visor))
            .collect();
        let caben: Vec<&&Optimizacion> = del_visor.iter().filter(|o| o.coste <= tope).collect();
        if caben.is_empty() {
            if let Some(o) = del_visor.first() {
                r = r.con(o.bandera);
            }
        } else {
            for o in caben {
                r = r.con(o.bandera);
            }
        }
    }
    r
}

/// **Lo que se ofrece al notar que va lento** en `visor`: sus
/// optimizaciones que aun no estan puestas (`puestas`), de la que menos se
/// nota a la que mas, sin las que el usuario apago a mano (`apagadas`).
pub fn ofrecidas(visor: Visor, puestas: Ahorro, apagadas: Ahorro) -> Vec<Optimizacion> {
    OPTIMIZACIONES
        .iter()
        .filter(|o| o.visores.contains(&visor))
        .filter(|o| !puestas.contiene(o.bandera) && !apagadas.contiene(o.bandera))
        .copied()
        .collect()
}

// ---------------------------------------------------------------------------
// Cuando sale el aviso (Android `ReglasDelAviso`)

pub const DIA_MS: i64 = 86_400_000;
pub const DIAS_TRAS_DESCARTAR: i64 = 3;
pub const DIAS_MAXIMOS: i64 = 30;
pub const HORAS_ENTRE_AVISOS: i64 = 6;

/// Lo recordado de un visor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Historial {
    /// Antes de cuando no se vuelve a preguntar (0: cuando sea).
    pub no_antes_de: i64,
    /// Cuantas veces seguidas se dijo que no.
    pub descartes: u32,
}

/// Lo que hay en el momento de decidir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Momento {
    pub ahora_ms: i64,
    pub avisos_encendidos: bool,
    pub hay_que_ofrecer: bool,
    /// Se esta usando ahora mismo (un gesto, la rueda): nunca a mitad.
    pub en_uso: bool,
    pub ya_avisado_en_esta_ventana: bool,
    /// Cuando salio el ultimo aviso de cualquier visor (0: nunca).
    pub ultimo_aviso_ms: i64,
}

/// **Si puede salir el aviso**: encendido, con algo que ofrecer, nunca a
/// mitad de un gesto, una vez por ventana abierta, pasado el plazo de este
/// visor y al menos [`HORAS_ENTRE_AVISOS`] desde el ultimo de cualquiera.
pub fn puede_avisar(h: Historial, m: Momento) -> bool {
    m.avisos_encendidos
        && m.hay_que_ofrecer
        && !m.en_uso
        && !m.ya_avisado_en_esta_ventana
        && m.ahora_ms >= h.no_antes_de
        && (m.ultimo_aviso_ms <= 0
            || m.ahora_ms - m.ultimo_aviso_ms >= HORAS_ENTRE_AVISOS * 3_600_000)
}

/// Dijo «Ahora no»: tres dias, luego seis, doce… hasta treinta.
pub fn al_descartar(h: Historial, ahora_ms: i64) -> Historial {
    let descartes = h.descartes + 1;
    let dias = (DIAS_TRAS_DESCARTAR << (descartes - 1).min(8)).min(DIAS_MAXIMOS);
    Historial {
        no_antes_de: ahora_ms + dias * DIA_MS,
        descartes,
    }
}

/// Fue a los ajustes: un dia de respiro, y los «no» de antes se olvidan.
pub fn al_aplicar(ahora_ms: i64) -> Historial {
    Historial {
        no_antes_de: ahora_ms + DIA_MS,
        descartes: 0,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_optimizacion_es_una_bandera_distinta_y_van_por_coste() {
        let mut todas = Ahorro::NADA;
        for o in OPTIMIZACIONES {
            assert!(!todas.contiene(o.bandera), "{} repetida", o.id);
            todas = todas.con(o.bandera);
            assert!(!o.visores.is_empty());
        }
        assert_eq!(todas, Ahorro::TODAS);
        assert!(OPTIMIZACIONES.windows(2).all(|w| w[0].coste <= w[1].coste));
    }

    #[test]
    fn lo_recomendado_sigue_a_la_gama_y_a_lo_lento() {
        // Un equipo de hoy que va bien: nada mas que lo automatico.
        assert_eq!(recomendadas(Gama::Alta, Ahorro::NADA, &[]), Ahorro::NADA);
        // La media: menos detalle al moverse.
        assert_eq!(
            recomendadas(Gama::Media, Ahorro::NADA, &[]),
            Ahorro::DETALLE
        );
        // La baja: todo lo que apenas se nota y lo de moverse, no las imagenes.
        let b = recomendadas(Gama::Baja, Ahorro::NADA, &[]);
        assert!(b.contiene(Ahorro::ANIMACIONES | Ahorro::PRECARGA | Ahorro::DETALLE));
        assert!(!b.contiene(Ahorro::IMAGENES));
        // Y el dibujo ligero de los PDF (Android: ligero en la gama baja).
        assert!(b.contiene(Ahorro::PDF_LIGERO));
        assert!(!recomendadas(Gama::Media, Ahorro::NADA, &[]).contiene(Ahorro::PDF_LIGERO));
        // Un chat un poco lento en uno de hoy: lo barato del chat.
        let c = recomendadas(Gama::Alta, Ahorro::NADA, &[(Visor::Chat, 1.3)]);
        assert!(c.contiene(Ahorro::ANIMACIONES) && !c.contiene(Ahorro::RUEDA_SUAVE));
        // Muy lento en los documentos: tambien las imagenes.
        let d = recomendadas(Gama::Alta, Ahorro::NADA, &[(Visor::Documentos, 3.0)]);
        assert!(d.contiene(Ahorro::IMAGENES | Ahorro::DETALLE));
        // Caso negativo: una gravedad de ir bien no suma nada.
        assert_eq!(
            recomendadas(Gama::Alta, Ahorro::NADA, &[(Visor::Chat, 1.0)]),
            Ahorro::NADA
        );
    }

    #[test]
    fn se_ofrece_lo_que_falta_y_no_lo_apagado() {
        let o = ofrecidas(Visor::Chat, Ahorro::ANIMACIONES, Ahorro::FONDO_VIVO);
        assert!(o.iter().all(|x| x.visores.contains(&Visor::Chat)));
        assert!(
            !o.iter()
                .any(|x| x.bandera == Ahorro::ANIMACIONES || x.bandera == Ahorro::FONDO_VIVO)
        );
        assert!(o.iter().any(|x| x.bandera == Ahorro::EFECTOS));
        assert!(ofrecidas(Visor::Documentos, Ahorro::TODAS, Ahorro::NADA).is_empty());
    }

    #[test]
    fn el_aviso_no_da_la_lata() {
        let m = Momento {
            ahora_ms: 10 * DIA_MS,
            avisos_encendidos: true,
            hay_que_ofrecer: true,
            en_uso: false,
            ya_avisado_en_esta_ventana: false,
            ultimo_aviso_ms: 0,
        };
        let h = Historial::default();
        assert!(puede_avisar(h, m));
        // Casos negativos, uno por regla.
        assert!(!puede_avisar(
            h,
            Momento {
                avisos_encendidos: false,
                ..m
            }
        ));
        assert!(!puede_avisar(
            h,
            Momento {
                hay_que_ofrecer: false,
                ..m
            }
        ));
        assert!(!puede_avisar(h, Momento { en_uso: true, ..m }));
        assert!(!puede_avisar(
            h,
            Momento {
                ya_avisado_en_esta_ventana: true,
                ..m
            }
        ));
        assert!(!puede_avisar(
            h,
            Momento {
                ultimo_aviso_ms: m.ahora_ms - 3_600_000,
                ..m
            }
        ));
        // «Ahora no»: 3 dias, luego 6, 12, 24 y 30 como mucho.
        let mut h = Historial::default();
        let mut dias = Vec::new();
        for _ in 0..6 {
            h = al_descartar(h, 0);
            dias.push(h.no_antes_de / DIA_MS);
        }
        assert_eq!(dias, [3, 6, 12, 24, 30, 30]);
        assert!(!puede_avisar(
            al_descartar(Historial::default(), m.ahora_ms),
            m
        ));
        let a = al_aplicar(0);
        assert_eq!((a.no_antes_de, a.descartes), (DIA_MS, 0));
    }
}
