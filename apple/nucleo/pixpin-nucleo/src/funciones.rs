//! **La pestana Funciones** de la ventana de los chats (Windows 2e0da60,
//! b313007, 768b73f y 9620ac8, 25-oct-2026), del lado del Mac: la segunda
//! parte del interruptor Chat · Funciones (antes «Figuras»), que cambia la
//! columna de la lista por una rejilla de mosaicos grandes. Es
//! `ventana_chat/funciones.rs` de Windows sin pintar nada, sobre
//! `pindesk_ui::funciones`, que es el mismo crate: el orden, las claves, donde
//! cae cada mosaico y las flechas son los de Windows. Los textos salen del
//! mismo catalogo (`funciones-*` de `pindesk-store`), y el icono y el color
//! de cada mosaico son los de la tabla de `docs/ui-funciones-y-chats.md`.
//!
//! Swift pinta, apunta el raton y hace lo pulsado (`FuncionesDeLaLista`).

use pindesk_geom::{Punto, Rect};
use pindesk_store::ajustes::PreferenciaIdioma;
use pindesk_store::idioma::{Catalogo, resolver_idioma};
use pindesk_ui::funciones::{self as ui, Funcion, Paso};

/// Cada funcion de la rejilla (`pindesk_ui::funciones::Funcion`), en su orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum FuncionDeLaLista {
    Grabar,
    Lienzo,
    Tareas,
    Timeline,
    /// Abre Tareas en su vista Horario (Windows 9620ac8).
    Horario,
    Galeria,
    Figuras,
    /// Todos los cuadernos de todos los chats (Windows cef497e9).
    Cuadernos,
    /// Un lienzo en modo cuaderno: su primera hoja A4 de papel (Windows 0d291f7b).
    CuadernoDelLienzo,
    /// Abrir un archivo del Mac en su visor.
    Abrir,
    /// «¿Qué color de tema quieres?» de Ajustes.
    Color,
}

impl From<Funcion> for FuncionDeLaLista {
    fn from(f: Funcion) -> Self {
        match f {
            Funcion::Grabar => FuncionDeLaLista::Grabar,
            Funcion::Lienzo => FuncionDeLaLista::Lienzo,
            Funcion::Tareas => FuncionDeLaLista::Tareas,
            Funcion::Timeline => FuncionDeLaLista::Timeline,
            Funcion::Horario => FuncionDeLaLista::Horario,
            Funcion::Galeria => FuncionDeLaLista::Galeria,
            Funcion::Figuras => FuncionDeLaLista::Figuras,
            Funcion::Cuadernos => FuncionDeLaLista::Cuadernos,
            Funcion::CuadernoDelLienzo => FuncionDeLaLista::CuadernoDelLienzo,
            Funcion::Abrir => FuncionDeLaLista::Abrir,
            Funcion::Color => FuncionDeLaLista::Color,
        }
    }
}

/// El icono (Material, el nombre de `TrazadosMaterial`) y el color del
/// circulo de cada funcion: el mismo de dia y de noche, con el icono en
/// blanco encima (`icono` y `acento` de Windows).
fn icono_y_color(f: Funcion) -> (&'static str, u32) {
    match f {
        Funcion::Grabar => ("mic", 0xE5484D),
        Funcion::Lienzo => ("draw", 0x8E4EC6),
        Funcion::Tareas => ("checklist", 0x1F7A3A),
        Funcion::Timeline => ("timeline", 0x0090FF),
        Funcion::Horario => ("calendar_month", 0xF76B15),
        Funcion::Galeria => ("photo_library", 0x12A594),
        Funcion::Figuras => ("layers", 0x3E63DD),
        Funcion::Cuadernos => ("menu_book", 0x7A5900),
        Funcion::CuadernoDelLienzo => ("edit_note", 0xAB4ABA),
        Funcion::Abrir => ("folder", 0x0A84FF),
        Funcion::Color => ("palette", 0xD6409F),
    }
}

/// Un mosaico, con lo que lleva escrito.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MosaicoDeFunciones {
    pub funcion: FuncionDeLaLista,
    /// El nombre estable (`grabar`, `lienzo`…), el mismo en todos los aparatos.
    pub nombre: String,
    pub titulo: String,
    /// La linea de debajo del titulo.
    pub detalle: String,
    /// El icono Material del circulo.
    pub icono: String,
    /// El color del circulo, `0xRRGGBB`.
    pub color: u32,
}

/// Los textos de la pestana y del interruptor, en el idioma de la app.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TextosDeFunciones {
    /// Las dos partes del interruptor de la barra.
    pub interruptor_chat: String,
    pub interruptor_funciones: String,
    /// «Funciones», encima de la rejilla.
    pub titulo: String,
    /// Un mosaico por funcion, en el orden en que salen.
    pub mosaicos: Vec<MosaicoDeFunciones>,
}

/// **Los textos de Funciones** para `locale` (`es-ES`, `en_US`…; cualquiera
/// que no sea espanol, en ingles, como `resolver_idioma`).
#[uniffi::export]
pub fn textos_de_funciones(locale: String) -> TextosDeFunciones {
    let textos = Catalogo::nuevo(resolver_idioma(&locale, PreferenciaIdioma::Sistema));
    TextosDeFunciones {
        interruptor_chat: textos.t("proyectos-interruptor-chat"),
        interruptor_funciones: textos.t("proyectos-interruptor-funciones"),
        titulo: textos.t("funciones-titulo"),
        mosaicos: Funcion::TODAS
            .iter()
            .map(|f| {
                let (icono, color) = icono_y_color(*f);
                MosaicoDeFunciones {
                    funcion: (*f).into(),
                    nombre: f.nombre().to_string(),
                    titulo: textos.t(f.clave_titulo()),
                    detalle: textos.t(f.clave_detalle()),
                    icono: icono.to_string(),
                    color,
                }
            })
            .collect(),
    }
}

/// Un rectangulo en puntos de la columna, con el cero en su esquina.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct CajaDeMosaico {
    pub x: i32,
    pub y: i32,
    pub ancho: u32,
    pub alto: u32,
}

impl From<Rect> for CajaDeMosaico {
    fn from(r: Rect) -> Self {
        CajaDeMosaico {
            x: r.x,
            y: r.y,
            ancho: r.ancho,
            alto: r.alto,
        }
    }
}

/// Donde va cada cosa de la pestana (`pindesk_ui::funciones::Rejilla`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RejillaDeFunciones {
    /// La franja del titulo (vacia si solo caben iconos).
    pub titulo: CajaDeMosaico,
    /// Uno por funcion, en el orden de [`textos_de_funciones`].
    pub mosaicos: Vec<CajaDeMosaico>,
    pub columnas: u32,
    /// Tan estrecha que solo caben los iconos, en una columna de cuadrados.
    pub solo_iconos: bool,
    /// Los mosaicos llevan su linea de descripcion; si no, el icono va a la
    /// izquierda del titulo.
    pub con_detalle: bool,
}

/// **La rejilla en una columna de `ancho` x `alto` puntos** (la de la
/// lista): las mismas cuentas que Windows a escala 100, con el radio, los
/// lados y las letras de `pindesk_ui::funciones` (ver [`medidas_de_funciones`]).
#[uniffi::export]
pub fn rejilla_de_funciones(ancho: u32, alto: u32) -> RejillaDeFunciones {
    let zona = Rect {
        x: 0,
        y: 0,
        ancho,
        alto,
    };
    let g = ui::rejilla(zona, Funcion::TODAS.len(), 100);
    RejillaDeFunciones {
        titulo: g.titulo.into(),
        mosaicos: g.mosaicos.iter().map(|r| (*r).into()).collect(),
        columnas: g.columnas as u32,
        solo_iconos: g.solo_iconos,
        con_detalle: g.con_detalle,
    }
}

/// El mosaico bajo el punto `x, y` de la columna, si cae en alguno.
#[uniffi::export]
pub fn funcion_en_la_rejilla(r: RejillaDeFunciones, x: i32, y: i32) -> Option<u32> {
    let p = Punto { x, y };
    r.mosaicos
        .iter()
        .position(|c| {
            Rect {
                x: c.x,
                y: c.y,
                ancho: c.ancho,
                alto: c.alto,
            }
            .contiene(p)
        })
        .map(|i| i as u32)
}

/// **La funcion bajo el punto `x, y`** de una columna de `ancho` x `alto`
/// (la de la lista), si cae en un mosaico: la rejilla y la funcion de cada
/// mosaico salen de la misma cuenta (`Funcion::TODAS` en su orden, como
/// `funcion_en` de Windows), asi que lo pulsado es siempre lo que se ve ahi.
/// Swift la usa para el clic y el raton en vez de fiarse de donde SwiftUI
/// cree que esta cada mosaico (el usuario: «pulsar Grabar abre Figuras»).
#[uniffi::export]
pub fn funcion_en_el_punto(ancho: u32, alto: u32, x: i32, y: i32) -> Option<FuncionDeLaLista> {
    let i = funcion_en_la_rejilla(rejilla_de_funciones(ancho, alto), x, y)?;
    Funcion::TODAS.get(i as usize).map(|f| (*f).into())
}

/// Las medidas con que se pinta un mosaico (`pindesk_ui::funciones`).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct MedidasDeFunciones {
    pub radio: f32,
    pub icono_lado: f32,
    pub relleno: f32,
    pub tam_titulo: f32,
    pub tam_detalle: f32,
    /// La letra del titulo «Funciones».
    pub tam_titulo_rejilla: f32,
}

#[uniffi::export]
pub fn medidas_de_funciones() -> MedidasDeFunciones {
    MedidasDeFunciones {
        radio: ui::RADIO,
        icono_lado: ui::ICONO_LADO as f32,
        relleno: ui::RELLENO as f32,
        tam_titulo: ui::TAM_TITULO,
        tam_detalle: ui::TAM_DETALLE,
        tam_titulo_rejilla: ui::TITULO_TAM,
    }
}

/// Una tecla con el teclado en la rejilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TeclaDeFunciones {
    Izquierda,
    Derecha,
    Arriba,
    Abajo,
    Inicio,
    Fin,
    Tab,
    /// Intro o Espacio.
    Hacer,
    Escape,
}

/// Lo que contesta la rejilla a una tecla (`Respuesta` de Windows).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RespuestaDeFunciones {
    /// El mosaico elegido despues de la tecla.
    pub elegida: Option<u32>,
    /// La funcion que hay que hacer (Intro o Espacio con uno elegido).
    pub hacer: Option<FuncionDeLaLista>,
    /// Escape: de vuelta al chat.
    pub volver: bool,
}

/// **Una tecla en la rejilla** desde `elegida`, con `columnas` (las de la
/// rejilla que se ve): flechas, Inicio y Fin recorren sin dar la vuelta
/// (`pindesk_ui::funciones::mover`), Tab si da la vuelta, Intro o Espacio
/// hacen el elegido (sin ninguno, eligen el primero) y Escape vuelve al chat.
#[uniffi::export]
pub fn tecla_en_funciones(
    elegida: Option<u32>,
    tecla: TeclaDeFunciones,
    columnas: u32,
) -> RespuestaDeFunciones {
    let cuantos = Funcion::TODAS.len();
    let desde = elegida.map(|i| i as usize);
    let mover = |paso| ui::mover(desde, paso, columnas as usize, cuantos).map(|i| i as u32);
    let sigue = |elegida| RespuestaDeFunciones {
        elegida,
        hacer: None,
        volver: false,
    };
    match tecla {
        TeclaDeFunciones::Izquierda => sigue(mover(Paso::Izquierda)),
        TeclaDeFunciones::Derecha => sigue(mover(Paso::Derecha)),
        TeclaDeFunciones::Arriba => sigue(mover(Paso::Arriba)),
        TeclaDeFunciones::Abajo => sigue(mover(Paso::Abajo)),
        TeclaDeFunciones::Inicio => sigue(mover(Paso::Inicio)),
        TeclaDeFunciones::Fin => sigue(mover(Paso::Fin)),
        // Tab da la vuelta, como en cualquier grupo de botones.
        TeclaDeFunciones::Tab => sigue(Some(desde.map_or(0, |i| (i + 1) % cuantos) as u32)),
        TeclaDeFunciones::Hacer => match desde.and_then(|i| Funcion::TODAS.get(i)) {
            Some(f) => RespuestaDeFunciones {
                elegida,
                hacer: Some((*f).into()),
                volver: false,
            },
            None => sigue(Some(0)),
        },
        TeclaDeFunciones::Escape => RespuestaDeFunciones {
            elegida,
            hacer: None,
            volver: true,
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_textos_van_en_el_orden_de_windows_en_los_dos_idiomas() {
        let es = textos_de_funciones("es-ES".into());
        assert_eq!(es.interruptor_chat, "Chat");
        assert_eq!(es.interruptor_funciones, "Funciones");
        assert_eq!(es.titulo, "Funciones");
        let nombres: Vec<_> = es.mosaicos.iter().map(|m| m.nombre.as_str()).collect();
        assert_eq!(
            nombres,
            [
                "grabar", "lienzo", "cuaderno-lienzo", "tareas", "timeline", "horario", "galeria",
                "figuras", "cuadernos", "abrir", "color"
            ]
        );
        assert_eq!(es.mosaicos[0].titulo, "Grabar reunión");
        assert_eq!(
            es.mosaicos[0].detalle,
            "Clase o reunión, con capturas y transcripción"
        );
        assert_eq!(es.mosaicos[6].titulo, "Capturas");
        assert_eq!(es.mosaicos[5].funcion, FuncionDeLaLista::Horario);
        assert_eq!(es.mosaicos[5].icono, "calendar_month");
        assert_eq!(es.mosaicos[5].color, 0xF76B15);
        let en = textos_de_funciones("en_US".into());
        assert_eq!(en.interruptor_funciones, "Functions");
        assert_eq!(en.mosaicos[5].titulo, "Timetable");
        assert_eq!(en.mosaicos[7].titulo, "Shapes");
        // Caso negativo: ningun texto se queda en su clave.
        for m in es.mosaicos.iter().chain(&en.mosaicos) {
            assert!(!m.titulo.starts_with("funciones-"), "{m:?}");
            assert!(!m.detalle.starts_with("funciones-"), "{m:?}");
        }
    }

    #[test]
    fn la_rejilla_de_la_lista_de_siempre_es_la_de_windows() {
        // Con once mosaicos (Windows 0d291f7b) caben a su alto con 900.
        let g = rejilla_de_funciones(320, 900);
        assert_eq!(g.columnas, 2);
        assert!(g.con_detalle && !g.solo_iconos);
        assert_eq!(g.mosaicos.len(), 11);
        assert_eq!(g.titulo.alto, ui::TITULO_ALTO);
        assert_eq!(g.mosaicos[0].x, ui::MARGEN as i32);
        assert_eq!(g.mosaicos[0].alto, ui::MOSAICO_ALTO);
        let c = g.mosaicos[2];
        assert_eq!(
            funcion_en_la_rejilla(g.clone(), c.x + 5, c.y + 5),
            Some(2),
            "el tercero"
        );
        // Caso negativo: en el titulo no hay mosaico.
        assert_eq!(funcion_en_la_rejilla(g.clone(), 20, 10), None);
        // Estrecha: solo iconos.
        assert!(rejilla_de_funciones(72, 700).solo_iconos);
    }

    #[test]
    fn cada_mosaico_hace_lo_suyo_donde_se_ve() {
        use FuncionDeLaLista as F;
        // Lo que dice cada mosaico y lo que hace al pulsarlo: el titulo,
        // su funcion y el mosaico en ese sitio de la rejilla van atados.
        let esperado = [
            ("grabar", "Grabar reunión", F::Grabar),
            ("lienzo", "Nuevo lienzo", F::Lienzo),
            ("cuaderno-lienzo", "Cuaderno de hojas", F::CuadernoDelLienzo),
            ("tareas", "Tareas", F::Tareas),
            ("timeline", "Timeline", F::Timeline),
            ("horario", "Horario", F::Horario),
            ("galeria", "Capturas", F::Galeria),
            ("figuras", "Figuras", F::Figuras),
            ("cuadernos", "Cuadernos", F::Cuadernos),
            ("abrir", "Abrir un archivo", F::Abrir),
            ("color", "Color del tema", F::Color),
        ];
        let es = textos_de_funciones("es-ES".into());
        // De la lista de siempre a una columna ancha o bajita: mismos atados.
        for (ancho, alto) in [(320, 700), (900, 700), (320, 300), (72, 700), (200, 900)] {
            let g = rejilla_de_funciones(ancho, alto);
            assert_eq!(g.mosaicos.len(), esperado.len());
            for (i, (nombre, titulo, f)) in esperado.iter().enumerate() {
                let m = &es.mosaicos[i];
                assert_eq!((m.nombre.as_str(), m.funcion), (*nombre, *f));
                assert_eq!(m.titulo, *titulo, "{nombre}");
                let c = g.mosaicos[i];
                // El centro y las cuatro esquinas (por dentro) del mosaico.
                let (dx, dy) = (c.ancho as i32 - 1, c.alto as i32 - 1);
                for (x, y) in [
                    (c.x + dx / 2, c.y + dy / 2),
                    (c.x, c.y),
                    (c.x + dx, c.y),
                    (c.x, c.y + dy),
                    (c.x + dx, c.y + dy),
                ] {
                    assert_eq!(
                        funcion_en_el_punto(ancho, alto, x, y),
                        Some(*f),
                        "{nombre} en {ancho}x{alto} ({x}, {y})"
                    );
                }
            }
        }
        // Caso negativo: el titulo y lo de fuera no son de ningun mosaico
        // (y el rincon de arriba, donde empieza la columna, no es Figuras).
        assert_eq!(funcion_en_el_punto(320, 700, 2, 2), None);
        assert_eq!(funcion_en_el_punto(320, 700, -5, 100), None);
        assert_eq!(funcion_en_el_punto(320, 700, 10, 690), None);
        // Los mosaicos no se pisan: cada punto es de uno solo.
        let g = rejilla_de_funciones(320, 700);
        for (i, a) in g.mosaicos.iter().enumerate() {
            for b in &g.mosaicos[i + 1..] {
                let fuera = a.x + a.ancho as i32 <= b.x
                    || b.x + b.ancho as i32 <= a.x
                    || a.y + a.alto as i32 <= b.y
                    || b.y + b.alto as i32 <= a.y;
                assert!(fuera, "{a:?} pisa {b:?}");
            }
        }
    }

    #[test]
    fn el_teclado_hace_lo_mismo_que_en_windows() {
        use TeclaDeFunciones as T;
        // Sin elegido, la primera flecha elige el primero y Intro lo hace.
        let r = tecla_en_funciones(None, T::Abajo, 2);
        assert_eq!(r.elegida, Some(0));
        let r = tecla_en_funciones(r.elegida, T::Hacer, 2);
        assert_eq!(r.hacer, Some(FuncionDeLaLista::Grabar));
        let r = tecla_en_funciones(Some(0), T::Derecha, 2);
        assert_eq!(r.elegida, Some(1));
        assert_eq!(
            tecla_en_funciones(Some(1), T::Abajo, 2).elegida,
            Some(3),
            "Tareas"
        );
        // Tab da la vuelta; las flechas no.
        assert_eq!(tecla_en_funciones(Some(10), T::Tab, 2).elegida, Some(0));
        assert_eq!(tecla_en_funciones(Some(10), T::Derecha, 2).elegida, Some(10));
        // Intro sin elegido elige el primero sin hacer nada.
        let r = tecla_en_funciones(None, T::Hacer, 2);
        assert_eq!((r.elegida, r.hacer), (Some(0), None));
        assert!(tecla_en_funciones(Some(3), T::Escape, 2).volver);
        assert!(!tecla_en_funciones(Some(3), T::Fin, 2).volver);
    }
}
