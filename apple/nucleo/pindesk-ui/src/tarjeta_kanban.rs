//! **La tarjeta de una tarea en el tablero de Tareas, como la de Android**
//! (`TodasLasTareasActivity.Tarjeta` y `SubtareasDeLaTarjeta.kt`, Android
//! 0.279, 8-dic-2026), las cuentas sin pintar nada.
//!
//! El usuario (9-dic-2026): «no trajiste las funciones de tareas, traelas
//! como son en Android». En el PC cada tarea era un cuadrado con su primera
//! foto de fondo o el degradado de su lista; en el telefono es una tarjeta de
//! cristal, y es la que se queda:
//!
//! - a la izquierda, la **raya del color de su lista**;
//! - arriba la tarea: la **casilla**, y a su lado, de arriba abajo, el titulo
//!   (con el punto de la urgencia delante), las chapitas, la nota, las
//!   miniaturas de sus imagenes, la hora a la que avisa (en rojo si ya paso),
//!   la **chapa de como avisa** y la edad; a la derecha, el **«⋮»** con su
//!   menu ([`menu`]);
//! - debajo, a todo lo ancho, sus **subtareas**: la fila de progreso
//!   «▸ ▬▬▬ 2/5» (plegadas de serie, [`desplegada`]) y, desplegadas, un
//!   renglon por subtarea con su casilla, su texto y su «⋮».
//!
//! Lo hecho es la misma tarjeta, atenuada y tachada. Las medidas son las del
//! movil en dp, un poco mas justas donde el movil pide 48 para el dedo: en el
//! escritorio se apunta con el raton.
//!
//! Tambien aqui lo poco que decide el tablero sobre sus columnas: el filo y
//! el tinte ([`filo_de_columna`], [`tinte_de_columna`]) y las listas vacias
//! entre las demas ([`con_las_vacias`]), y cuanto dura el resalte de una
//! tarea a la que se va ([`DURA_RESALTE_MS`]).

/// Una caja en pixeles logicos, desde la esquina de la tarjeta.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub fn abajo(&self) -> f32 {
        self.y + self.alto
    }
}

// ------------------------------------------------------------------ medidas

/// El relleno de la tarjeta (`padding(start = 6, end = 2, top = 4, bottom = 4)`).
pub const RELLENO_IZQ: f32 = 6.0;
pub const RELLENO_DER: f32 = 2.0;
pub const RELLENO_ARRIBA: f32 = 4.0;
pub const RELLENO_ABAJO: f32 = 4.0;
/// La raya del color de su lista: a 3 del borde, de 4 de ancho, a 10 de
/// arriba y de abajo.
pub const RAYA_X: f32 = 3.0;
pub const RAYA_ANCHO: f32 = 4.0;
pub const RAYA_MARGEN: f32 = 10.0;
/// El radio de la tarjeta (`RoundedCornerShape(16.dp)`).
pub const RADIO: f32 = 16.0;
/// El objetivo de la casilla de la tarea (el dibujo de 24 va en medio).
pub const CASILLA: f32 = 40.0;
/// El objetivo del «⋮».
pub const MAS: f32 = 36.0;
/// Lo que baja el texto respecto a la casilla, lo que deja debajo y lo que
/// va entre pieza y pieza (`padding(top = 12, bottom = 6)`, `spacedBy(4)`).
pub const TEXTO_ARRIBA: f32 = 10.0;
pub const TEXTO_ABAJO: f32 = 6.0;
pub const ENTRE: f32 = 4.0;
/// El punto de la urgencia delante del titulo y su aire.
pub const PUNTO: f32 = 8.0;
pub const AIRE_PUNTO: f32 = 6.0;
/// Una miniatura de sus imagenes, y lo que va entre dos.
pub const MINIATURA: f32 = 48.0;
pub const ENTRE_MINIATURAS: f32 = 4.0;
/// Las subtareas empiezan un poco a la derecha del borde de la raya.
pub const SUB_IZQ: f32 = 8.0;
/// La fila de progreso (en el movil 48, para el pulgar).
pub const PROGRESO: f32 = 34.0;
/// La barra del progreso: su alto.
pub const BARRA: f32 = 4.0;
/// Lo menos que mide el renglon de una subtarea, su casilla y su «⋮».
pub const SUB_MIN: f32 = 32.0;
pub const SUB_CASILLA: f32 = 32.0;
pub const SUB_MAS: f32 = 30.0;
/// Lo que se sangra cada nivel (`SANGRIA_DE_SUBTAREA`).
pub const SANGRIA: f32 = 18.0;
/// Como mucho, los renglones de la nota y de una subtarea.
pub const RENGLONES_NOTA: usize = 3;
pub const RENGLONES_SUB: usize = 3;

/// Lo que queda para el texto de la tarea en una tarjeta de `ancho`: entre
/// la casilla y el «⋮».
pub fn ancho_del_texto(ancho: f32) -> f32 {
    (ancho - RELLENO_IZQ - CASILLA - MAS - RELLENO_DER).max(1.0)
}

/// Donde empieza el renglon de las subtareas y lo que mide (sin sangria).
fn franja_de_subtareas(ancho: f32) -> (f32, f32) {
    let x = RELLENO_IZQ + SUB_IZQ;
    (x, (ancho - x - RELLENO_DER).max(1.0))
}

/// Lo que queda para el texto de una subtarea de `nivel` (1 la de dentro de
/// la tarea, que va sin sangria): entre su casilla y su «⋮».
pub fn ancho_del_texto_de_sub(ancho: f32, nivel: u8) -> f32 {
    let (_, w) = franja_de_subtareas(ancho);
    (w - crate::tareas_padre::sangria(nivel, SANGRIA) - SUB_CASILLA - 4.0 - SUB_MAS).max(1.0)
}

// ---------------------------------------------------------------- disponer

/// Lo que lleva una tarjeta, con el alto que ya midio quien pinta (cero: no
/// la lleva).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Contenido {
    /// El titulo entero, en los renglones que haga falta.
    pub titulo: f32,
    /// La fila de chapitas (urgencia, etiquetas, prioridad de Jev).
    pub chapas: f32,
    /// La nota, hasta [`RENGLONES_NOTA`] renglones.
    pub nota: f32,
    /// Cuantas imagenes: una fila de miniaturas.
    pub imagenes: usize,
    /// El renglon «⏰ hoy 10:00» (solo si esta pendiente y tiene hora).
    pub hora: f32,
    /// La chapa de como avisa.
    pub nivel: f32,
    /// El pie: la edad.
    pub pie: f32,
    /// Sus subtareas, si tiene alguna.
    pub subtareas: Option<Subtareas>,
}

/// Las subtareas de una tarjeta: si se ven (desplegadas) y el alto de cada
/// renglon (medido con [`ancho_del_texto_de_sub`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Subtareas {
    pub desplegada: bool,
    pub renglones: Vec<f32>,
}

/// Donde va cada pieza de una tarjeta, desde su esquina.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Disposicion {
    pub raya: Caja,
    pub casilla: Caja,
    pub mas: Caja,
    /// Donde empieza el texto de la tarea y lo que mide de ancho.
    pub texto_x: f32,
    pub texto_ancho: f32,
    /// Lo alto de cada pieza de texto (la que no va, `None`).
    pub titulo: Option<f32>,
    pub chapas: Option<f32>,
    pub nota: Option<f32>,
    pub imagenes: Option<f32>,
    pub hora: Option<f32>,
    pub nivel: Option<f32>,
    pub pie: Option<f32>,
    /// La fila de la tarea entera (lo que elige la tarea como padre).
    pub tarea: Caja,
    /// La fila de progreso de las subtareas y cada renglon, desplegadas.
    pub progreso: Option<Caja>,
    pub subtareas: Vec<Caja>,
    /// Lo que mide la tarjeta.
    pub alto: f32,
}

/// **Coloca una tarjeta** de `ancho` con `c`.
pub fn disponer(ancho: f32, c: &Contenido) -> Disposicion {
    let mut d = Disposicion {
        texto_x: RELLENO_IZQ + CASILLA,
        texto_ancho: ancho_del_texto(ancho),
        ..Disposicion::default()
    };
    let arriba = RELLENO_ARRIBA;
    d.casilla = Caja {
        x: RELLENO_IZQ,
        y: arriba,
        ancho: CASILLA,
        alto: CASILLA,
    };
    d.mas = Caja {
        x: ancho - RELLENO_DER - MAS,
        y: arriba,
        ancho: MAS,
        alto: MAS,
    };
    // El texto, de arriba abajo; cada pieza que va, con [`ENTRE`] detras.
    let mut y = arriba + TEXTO_ARRIBA;
    let mut alguna = false;
    let mut poner = |alto: f32| -> Option<f32> {
        (alto > 0.0).then(|| {
            let aqui = y;
            y += alto + ENTRE;
            alguna = true;
            aqui
        })
    };
    d.titulo = poner(c.titulo);
    d.chapas = poner(c.chapas);
    d.nota = poner(c.nota);
    d.imagenes = poner(if c.imagenes > 0 { MINIATURA } else { 0.0 });
    d.hora = poner(c.hora);
    d.nivel = poner(c.nivel);
    d.pie = poner(c.pie);
    let fin_del_texto = if alguna { y - ENTRE } else { y } + TEXTO_ABAJO;
    let fin_de_la_tarea = fin_del_texto.max(arriba + CASILLA).max(arriba + MAS);
    d.tarea = Caja {
        x: 0.0,
        y: arriba,
        ancho,
        alto: fin_de_la_tarea - arriba,
    };
    let mut y = fin_de_la_tarea;
    if let Some(s) = &c.subtareas {
        let (x, w) = franja_de_subtareas(ancho);
        let p = Caja {
            x,
            y,
            ancho: w,
            alto: PROGRESO,
        };
        y += PROGRESO;
        d.progreso = Some(p);
        if s.desplegada {
            for alto in &s.renglones {
                let r = Caja {
                    x,
                    y,
                    ancho: w,
                    alto: alto.max(SUB_MIN),
                };
                y += r.alto;
                d.subtareas.push(r);
            }
        }
    }
    d.alto = y + RELLENO_ABAJO;
    d.raya = Caja {
        x: RAYA_X,
        y: RAYA_MARGEN,
        ancho: RAYA_ANCHO,
        alto: (d.alto - 2.0 * RAYA_MARGEN).max(0.0),
    };
    d
}

/// El alto de un renglon de subtarea con `texto_alto` de texto.
pub fn alto_de_renglon(texto_alto: f32) -> f32 {
    (texto_alto + 12.0).max(SUB_MIN)
}

/// **Si se ven las subtareas**: abiertas a mano, o porque la tarea o una de
/// sus subtareas es la elegida como padre (para ver como se apilan las
/// nuevas).
pub fn desplegada(abierta: bool, padre_dentro: bool) -> bool {
    abierta || padre_dentro
}

/// Lo que se llena de la barra de progreso (0 a 1).
pub fn lleno(hechas: usize, total: usize) -> f32 {
    if total == 0 {
        0.0
    } else {
        (hechas as f32 / total as f32).clamp(0.0, 1.0)
    }
}

/// Si la hora de aviso ya paso: se ensena en rojo.
pub fn hora_pasada(hora_local_ms: i64, ahora_local_ms: i64) -> bool {
    hora_local_ms < ahora_local_ms
}

// ------------------------------------------------------------------ cuando

/// **Cuando avisa, dicho como en Android** (`Tareas.textoDeHora`): «hoy
/// 10:00», «mañana 10:00», «ayer 10:00», «12 dic 10:00» o, de otro año,
/// «12 dic 2027 10:00». Quien pinta lo pone en el idioma de la app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cuando {
    Hoy(String),
    Manana(String),
    Ayer(String),
    Dia {
        dia: u32,
        mes: u32,
        anio: Option<i64>,
        hora: String,
    },
}

/// El dia civil (año, mes, dia) de un numero de dias desde 1970.
fn civil(dias: i64) -> (i64, u32, u32) {
    // Howard Hinnant, `civil_from_days`.
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// [`Cuando`] de la hora local `hora` contada desde `ahora` (ms locales).
pub fn cuando(hora: i64, ahora: i64) -> Cuando {
    const DIA: i64 = 86_400_000;
    let min = hora.rem_euclid(DIA) / 60_000;
    let hh = format!("{:02}:{:02}", min / 60, min % 60);
    let (d_hora, d_ahora) = (hora.div_euclid(DIA), ahora.div_euclid(DIA));
    match d_hora - d_ahora {
        0 => Cuando::Hoy(hh),
        1 => Cuando::Manana(hh),
        -1 => Cuando::Ayer(hh),
        _ => {
            let (y, m, d) = civil(d_hora);
            let (ya, _, _) = civil(d_ahora);
            Cuando::Dia {
                dia: d,
                mes: m,
                anio: (y != ya).then_some(y),
                hora: hh,
            }
        }
    }
}

// -------------------------------------------------------------------- menu

/// Una entrada del menu «⋮» de una tarea, en el orden de Android.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entrada {
    AnadirSubtarea,
    MoverA,
    /// «Recordar…» sin hora; «Otra hora…» con ella.
    Recordar,
    OtraHora,
    /// «Llamarme…»: la hora y la llamada de una vez (sin hora aun).
    Llamarme,
    /// «Nivel de aviso…» (con hora).
    ComoAvisa,
    /// «No recordar» (con hora).
    NoRecordar,
    Quitar,
}

/// **El menu «⋮» de una tarea**, como el de Android: lo que no se puede
/// hacer no se ofrece (una hecha no se recuerda; sin hora no hay que
/// olvidar).
pub fn menu(hecha: bool, con_hora: bool) -> Vec<Entrada> {
    let mut v = vec![Entrada::AnadirSubtarea, Entrada::MoverA];
    if !hecha {
        v.push(if con_hora {
            Entrada::OtraHora
        } else {
            Entrada::Recordar
        });
        v.push(if con_hora {
            Entrada::ComoAvisa
        } else {
            Entrada::Llamarme
        });
    }
    if con_hora {
        v.push(Entrada::NoRecordar);
    }
    v.push(Entrada::Quitar);
    v
}

// ---------------------------------------------------------------- columnas

/// **Si la columna lleva su filo** fino del color de su lista: la de
/// adonde va lo apuntado (con mas de una columna) y aquella sobre la que se
/// lleva una tarjeta.
pub fn filo_de_columna(es_destino: bool, columnas: usize, sobre: bool) -> bool {
    (es_destino && crate::tareas_padre::marcar_destino(columnas)) || sobre
}

/// **El tinte de una columna**, la opacidad del color de su lista de fondo
/// (Android `Kanban.tinteDeColumna`, «la tarjeta limpia»): ninguno, salvo
/// mientras se lleva una tarjeta encima, para ver donde caera.
pub fn tinte_de_columna(sobre: bool) -> f32 {
    if sobre { 0.16 } else { 0.0 }
}

/// **Las listas vacias entre las demas** (Android `Kanban.columnas`): sin
/// buscar, cada lista es una columna aunque no tenga tareas (es donde se
/// suelta una para empezar a llenarla). `orden` son las listas que ya se
/// ven, en su orden; cada una de las `n` que falte va detras de la que la
/// precede en el orden de las listas (la primera, delante de todo).
/// Buscando, nada cambia.
pub fn con_las_vacias(orden: &[usize], n: usize, buscando: bool) -> Vec<usize> {
    if buscando {
        return orden.to_vec();
    }
    let mut v: Vec<usize> = orden.iter().copied().filter(|&i| i < n).collect();
    for falta in (0..n).filter(|i| !orden.contains(i)) {
        // Detras de la mas cercana de antes que ya este; si no hay, al
        // principio.
        let sitio = (0..falta)
            .rev()
            .find_map(|antes| v.iter().position(|&x| x == antes))
            .map_or(0, |p| p + 1);
        v.insert(sitio, falta);
    }
    v
}

/// **Si la lista se llama como su chat** (Android `TodasLasTareas.mismoNombre`,
/// auditoria M-22): entonces el encabezado no repite el chat.
pub fn mismo_nombre(lista: &str, chat: &str) -> bool {
    lista.trim().to_lowercase() == chat.trim().to_lowercase()
}

/// Cuanto dura el resalte de la tarea a la que se va (desde Programadas o
/// el Horario): el filo de su color (Android, 1600 ms).
pub const DURA_RESALTE_MS: u64 = 1600;

/// **Si se busca**: con la lupa abierta, o con algo escrito (lo pedido
/// desde fuera abre la busqueda aunque no se tocara la lupa).
pub fn buscando(lupa_abierta: bool, texto: &str) -> bool {
    lupa_abierta || !texto.trim().is_empty()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_tarea_arriba_y_las_subtareas_debajo_a_todo_lo_ancho() {
        let c = Contenido {
            titulo: 22.0,
            chapas: 20.0,
            pie: 14.0,
            subtareas: Some(Subtareas {
                desplegada: true,
                renglones: vec![20.0, 40.0],
            }),
            ..Contenido::default()
        };
        let d = disponer(300.0, &c);
        // La casilla arriba a la izquierda y el «⋮» arriba a la derecha.
        assert_eq!(d.casilla.x, RELLENO_IZQ);
        assert_eq!(d.casilla.y, RELLENO_ARRIBA);
        assert_eq!(d.mas.x + d.mas.ancho, 300.0 - RELLENO_DER);
        // El texto entre los dos, una pieza tras otra.
        assert_eq!(d.texto_x, RELLENO_IZQ + CASILLA);
        assert_eq!(
            d.texto_ancho,
            300.0 - RELLENO_IZQ - CASILLA - MAS - RELLENO_DER
        );
        let t = d.titulo.unwrap();
        assert_eq!(t, RELLENO_ARRIBA + TEXTO_ARRIBA);
        assert_eq!(d.chapas, Some(t + 22.0 + ENTRE));
        assert_eq!(d.nota, None);
        assert_eq!(d.imagenes, None);
        assert_eq!(d.pie, Some(t + 22.0 + ENTRE + 20.0 + ENTRE));
        // Las subtareas debajo de la tarea, desde el borde de la raya y a
        // todo lo ancho: el progreso y un renglon por subtarea (como poco
        // SUB_MIN).
        let p = d.progreso.unwrap();
        assert_eq!(p.y, d.tarea.abajo());
        assert_eq!(p.x, RELLENO_IZQ + SUB_IZQ);
        assert_eq!(p.x + p.ancho, 300.0 - RELLENO_DER);
        assert_eq!(d.subtareas.len(), 2);
        assert_eq!(d.subtareas[0].y, p.abajo());
        assert_eq!(d.subtareas[0].alto, SUB_MIN);
        assert_eq!(d.subtareas[1].alto, 40.0);
        assert_eq!(d.alto, d.subtareas[1].abajo() + RELLENO_ABAJO);
        // La raya, del alto de la tarjeta menos sus margenes.
        assert_eq!(d.raya.alto, d.alto - 2.0 * RAYA_MARGEN);
    }

    #[test]
    fn plegadas_solo_se_ve_el_progreso_y_sin_texto_la_tarjeta_es_la_casilla() {
        let c = Contenido {
            titulo: 20.0,
            subtareas: Some(Subtareas {
                desplegada: false,
                renglones: vec![20.0, 20.0, 20.0],
            }),
            ..Contenido::default()
        };
        let d = disponer(280.0, &c);
        assert!(d.subtareas.is_empty());
        assert_eq!(d.alto, d.progreso.unwrap().abajo() + RELLENO_ABAJO);
        // Sin nada (una tarea de solo imagen que aun no llego): lo que mide
        // la casilla, y la raya no se sale.
        let d = disponer(280.0, &Contenido::default());
        assert_eq!(d.alto, RELLENO_ARRIBA + CASILLA + RELLENO_ABAJO);
        assert!(d.raya.alto >= 0.0);
        // Caso negativo: una tarjeta estrechisima no da anchos negativos.
        let d = disponer(10.0, &c);
        assert!(d.texto_ancho >= 1.0);
        assert!(ancho_del_texto_de_sub(10.0, 3) >= 1.0);
    }

    #[test]
    fn las_miniaturas_van_en_su_fila_de_48() {
        let c = Contenido {
            titulo: 20.0,
            imagenes: 3,
            hora: 16.0,
            nivel: 22.0,
            ..Contenido::default()
        };
        let d = disponer(300.0, &c);
        let i = d.imagenes.unwrap();
        assert_eq!(d.hora, Some(i + MINIATURA + ENTRE));
        assert_eq!(d.nivel, Some(i + MINIATURA + ENTRE + 16.0 + ENTRE));
        assert_eq!(d.tarea.abajo(), d.nivel.unwrap() + 22.0 + TEXTO_ABAJO);
    }

    #[test]
    fn la_sangria_quita_sitio_al_texto_de_la_subtarea() {
        let a = ancho_del_texto_de_sub(300.0, 1);
        let b = ancho_del_texto_de_sub(300.0, 2);
        assert_eq!(a - b, SANGRIA);
        assert_eq!(alto_de_renglon(10.0), SUB_MIN);
        assert_eq!(alto_de_renglon(40.0), 52.0);
    }

    #[test]
    fn el_menu_solo_ofrece_lo_que_se_puede_hacer_en_el_orden_de_android() {
        use Entrada::*;
        assert_eq!(
            menu(false, false),
            vec![AnadirSubtarea, MoverA, Recordar, Llamarme, Quitar]
        );
        assert_eq!(
            menu(false, true),
            vec![
                AnadirSubtarea,
                MoverA,
                OtraHora,
                ComoAvisa,
                NoRecordar,
                Quitar
            ]
        );
        // Hecha: ni recordar ni llamar; si tenia hora, se puede olvidar.
        assert_eq!(menu(true, false), vec![AnadirSubtarea, MoverA, Quitar]);
        assert_eq!(
            menu(true, true),
            vec![AnadirSubtarea, MoverA, NoRecordar, Quitar]
        );
    }

    #[test]
    fn las_subtareas_se_despliegan_a_mano_o_con_el_padre_dentro() {
        assert!(!desplegada(false, false));
        assert!(desplegada(true, false));
        assert!(desplegada(false, true));
        assert_eq!(lleno(1, 4), 0.25);
        assert_eq!(lleno(0, 0), 0.0);
        assert_eq!(lleno(9, 4), 1.0);
    }

    #[test]
    fn cuando_avisa_dicho_como_en_android() {
        const DIA: i64 = 86_400_000;
        // 9-dic-2026 a las 12:00 (dias desde 1970: 20796).
        let hoy = 20_796 * DIA;
        let ahora = hoy + 12 * 3_600_000;
        let a_las = |d: i64, h: i64, m: i64| hoy + d * DIA + h * 3_600_000 + m * 60_000;
        assert_eq!(cuando(a_las(0, 10, 0), ahora), Cuando::Hoy("10:00".into()));
        assert_eq!(
            cuando(a_las(1, 8, 5), ahora),
            Cuando::Manana("08:05".into())
        );
        assert_eq!(
            cuando(a_las(-1, 23, 59), ahora),
            Cuando::Ayer("23:59".into())
        );
        assert_eq!(
            cuando(a_las(3, 9, 30), ahora),
            Cuando::Dia {
                dia: 12,
                mes: 12,
                anio: None,
                hora: "09:30".into()
            }
        );
        // De otro año, con el año.
        assert_eq!(
            cuando(a_las(30, 9, 0), ahora),
            Cuando::Dia {
                dia: 8,
                mes: 1,
                anio: Some(2027),
                hora: "09:00".into()
            }
        );
        assert!(hora_pasada(a_las(0, 10, 0), ahora));
        assert!(!hora_pasada(a_las(0, 13, 0), ahora));
    }

    #[test]
    fn la_columna_limpia_solo_lleva_filo_y_tinte_cuando_hace_falta() {
        assert!(filo_de_columna(true, 3, false));
        // Con una sola columna no hace falta señalarla.
        assert!(!filo_de_columna(true, 1, false));
        assert!(filo_de_columna(false, 1, true));
        assert!(!filo_de_columna(false, 3, false));
        assert_eq!(tinte_de_columna(false), 0.0);
        assert_eq!(tinte_de_columna(true), 0.16);
    }

    #[test]
    fn las_listas_vacias_salen_entre_las_demas_sin_buscar() {
        // Se ven la 0, la 2 y la 4 (en ese orden): la 1 detras de la 0, la
        // 3 detras de la 2.
        assert_eq!(con_las_vacias(&[0, 2, 4], 5, false), vec![0, 1, 2, 3, 4]);
        // Con el orden de lo quieto: lo que falta va detras de su anterior.
        assert_eq!(con_las_vacias(&[2, 0], 4, false), vec![2, 3, 0, 1]);
        // Sin anterior que se vea: delante.
        assert_eq!(con_las_vacias(&[3], 4, false), vec![0, 1, 2, 3]);
        // Buscando, solo lo que coincide.
        assert_eq!(con_las_vacias(&[2], 4, true), vec![2]);
        // Caso negativo: un indice que ya no existe no se cuela.
        assert_eq!(con_las_vacias(&[7, 0], 2, false), vec![0, 1]);
    }

    #[test]
    fn se_busca_con_la_lupa_abierta_o_con_algo_escrito() {
        assert!(!buscando(false, ""));
        assert!(!buscando(false, "   "));
        assert!(buscando(true, ""));
        assert!(buscando(false, "pan"));
    }

    #[test]
    fn el_encabezado_no_repite_el_chat_si_se_llama_igual() {
        assert!(mismo_nombre("Estructuras", " estructuras "));
        assert!(mismo_nombre("ÁRBOL", "árbol"));
        // Caso negativo: parecido no es igual.
        assert!(!mismo_nombre("Estructuras", "Estructuras II"));
    }
}
