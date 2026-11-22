//! **Lo que ensenan los widgets del movil en el PC** (Android 0.242,
//! `widget/LogicaDeLosWidgets.kt`, 21-nov-2026): «Lista de un grupo», «Hoy»
//! y «Próxima clase».
//!
//! Windows no tiene widgets en el escritorio; lo que mas se les parece en
//! PinDesk son **los pines**: una ventanita fija encima de todo que se pone y
//! se quita (la lista de tareas sacada del chat ya era uno). Asi que alli
//! viven: la lista de un grupo es el pin de su lista (elegida desde la
//! bandeja), y «Hoy» y «Próxima clase» son dos pines nuevos que se ponen
//! desde la bandeja (`pines::widget`). Lo que deciden —que tareas salen y en
//! que orden, que dice cada fila, cual es la clase de ahora— esta aqui, sin
//! ventana, con sus pruebas: la app solo traduce sus listas y su horario a
//! estas piezas y pinta lo que sale.
//!
//! Los momentos van en **ms locales**, como los de las tareas (`⏰`) y los
//! del horario.

/// Cuantas filas como mucho (las de un pin pequeño; nadie repasa doscientas).
pub const MAX_FILAS: usize = 200;

/// El reloj de una tarea con hora y el telefono de una que llama.
pub const RELOJ: &str = "⏰";
pub const TELEFONO: &str = "📞";

/// Una tarea de una lista, ya leida por la app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tarea {
    /// Su numero en el documento: a quien se marca.
    pub indice: usize,
    /// Lo que se ensena, sin sus marcas.
    pub texto: String,
    pub hecha: bool,
    /// La hora a la que suena, si lleva (ms locales).
    pub hora: Option<i64>,
    /// Si en vez de sonar llama por telefono.
    pub llama: bool,
}

/// Una lista de tareas de un chat, con sus tareas **en el orden de su
/// pantalla** (lo urgente y lo que tiene hora delante).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lista {
    /// El `id` de su mensaje: lo que se guarda para saber cual es.
    pub codigo: String,
    pub titulo: String,
    /// Como se llama su chat.
    pub chat: String,
    /// Si es la de «Mensajes guardados» (el Inbox).
    pub guardados: bool,
    pub tareas: Vec<Tarea>,
}

impl Lista {
    pub fn pendientes(&self) -> usize {
        self.tareas.iter().filter(|t| !t.hecha).count()
    }
}

/// Una fila de un widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fila {
    /// La lista y el numero de la tarea.
    pub codigo: String,
    pub indice: usize,
    pub texto: String,
    /// Lo de debajo: la hora (y la lista, en «Hoy»).
    pub detalle: String,
}

/// El nombre con que se ensena una lista: su titulo o, sin el, su chat.
pub fn titulo_de(l: &Lista) -> String {
    if l.titulo.trim().is_empty() {
        l.chat.clone()
    } else {
        l.titulo.clone()
    }
}

/// «Inbox», «Pendientes · Obra Miraflores»: de que lista es una fila.
/// `sin_titulo` es lo que se dice de una lista sin nombre («Tareas»).
pub fn donde_de(l: &Lista, sin_titulo: &str) -> String {
    if l.guardados || l.chat == l.titulo {
        titulo_de(l)
    } else if l.titulo.trim().is_empty() {
        format!("{sin_titulo} · {}", l.chat)
    } else {
        format!("{} · {}", l.titulo, l.chat)
    }
}

// ------------------------------------------------------- lista de un grupo

/// Una lista que se puede elegir para el pin «Lista de un grupo».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListaParaElegir {
    pub codigo: String,
    pub titulo: String,
    /// Su chat, para distinguir dos «Pendientes» de proyectos distintos.
    pub chat: String,
    pub pendientes: usize,
}

/// Las listas que se ofrecen al elegir, en el orden de Tareas pero con las
/// que tienen algo pendiente delante: lo normal es querer a la vista una
/// lista que se esta usando.
pub fn listas_para_elegir(listas: &[Lista]) -> Vec<ListaParaElegir> {
    let mut v: Vec<(usize, &Lista)> = listas.iter().enumerate().collect();
    v.sort_by_key(|(i, l)| (l.pendientes() == 0, *i));
    v.into_iter()
        .map(|(_, l)| ListaParaElegir {
            codigo: l.codigo.clone(),
            titulo: titulo_de(l),
            chat: l.chat.clone(),
            pendientes: l.pendientes(),
        })
        .collect()
}

/// Lo que ensena el widget de una lista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoDeLista {
    /// Aun no se eligio ninguna.
    SinElegir,
    /// **La lista ya no esta** (se borro aqui, en el movil o en un chat
    /// compartido): como se llamaba, si se sabe.
    Borrada(Option<String>),
    /// La lista, con lo pendiente en el orden de su pantalla.
    Viva {
        codigo: String,
        titulo: String,
        filas: Vec<Fila>,
        pendientes: usize,
    },
}

/// «📞 ⏰ hoy 10:00», «⏰ 18:00» o nada: el detalle de una fila que ya sabe
/// su lista.
pub fn detalle_de_hora(
    hora: Option<i64>,
    llama: bool,
    hora_corta: &dyn Fn(i64) -> String,
) -> String {
    let Some(h) = hora else {
        return String::new();
    };
    let telefono = if llama {
        format!("{TELEFONO} ")
    } else {
        String::new()
    };
    format!("{telefono}{RELOJ} {}", hora_corta(h))
}

/// **El estado del widget de una lista**: la elegida (`codigo`, el `id` de
/// su mensaje) entre todas. Lo pendiente sale en el orden de su lista, sin
/// el nombre de la lista en cada fila (ya esta arriba): el detalle es la hora
/// a la que suena, si la lleva.
pub fn estado_de_lista(
    listas: &[Lista],
    codigo: Option<&str>,
    titulo_guardado: Option<&str>,
    hora_corta: &dyn Fn(i64) -> String,
    max: usize,
) -> EstadoDeLista {
    let Some(codigo) = codigo.filter(|c| !c.trim().is_empty()) else {
        return EstadoDeLista::SinElegir;
    };
    let Some(l) = listas.iter().find(|l| l.codigo == codigo) else {
        return EstadoDeLista::Borrada(titulo_guardado.map(str::to_string));
    };
    let filas = l
        .tareas
        .iter()
        .filter(|t| !t.hecha)
        .take(max)
        .map(|t| Fila {
            codigo: l.codigo.clone(),
            indice: t.indice,
            texto: t.texto.clone(),
            detalle: detalle_de_hora(t.hora, t.llama, hora_corta),
        })
        .collect();
    EstadoDeLista::Viva {
        codigo: l.codigo.clone(),
        titulo: titulo_de(l),
        filas,
        pendientes: l.pendientes(),
    }
}

// --------------------------------------------------------------------- hoy

/// El proximo recordatorio, para la linea de debajo de la cabecera de «Hoy».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proximo {
    pub cuando: i64,
    pub texto: String,
    pub codigo: String,
}

/// Lo que ensena «Hoy».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeHoy {
    pub filas: Vec<Fila>,
    pub proximo: Option<Proximo>,
}

/// **Lo de hoy**: las tareas pendientes que suenan hoy y las que sonaron y
/// siguen sin hacer (lo atrasado no se olvida porque haya pasado el dia), de
/// la mas temprana a la mas tardia; y **el proximo recordatorio** que aun no
/// ha sonado, sea de hoy o de otro dia. De todas las listas. El detalle lleva
/// la hora y la lista ([`donde_de`]).
pub fn de_hoy(
    listas: &[Lista],
    ahora: i64,
    hora_corta: &dyn Fn(i64) -> String,
    sin_titulo: &str,
    max: usize,
) -> DeHoy {
    const DIA: i64 = 86_400_000;
    let manana = (ahora.div_euclid(DIA) + 1) * DIA;
    let mut con_hora: Vec<(i64, &Lista, &Tarea)> = listas
        .iter()
        .flat_map(|l| {
            l.tareas
                .iter()
                .filter(|t| !t.hecha)
                .filter_map(move |t| t.hora.map(|h| (h, l, t)))
        })
        .collect();
    con_hora.sort_by(|a, b| (a.0, &a.1.codigo, a.2.indice).cmp(&(b.0, &b.1.codigo, b.2.indice)));
    let filas = con_hora
        .iter()
        .filter(|(h, _, _)| *h < manana)
        .take(max)
        .map(|(h, l, t)| Fila {
            codigo: l.codigo.clone(),
            indice: t.indice,
            texto: t.texto.clone(),
            detalle: format!(
                "{} · {}",
                detalle_de_hora(Some(*h), t.llama, hora_corta),
                donde_de(l, sin_titulo)
            ),
        })
        .collect();
    let proximo = con_hora
        .iter()
        .find(|(h, _, _)| *h > ahora)
        .map(|(h, l, t)| Proximo {
            cuando: *h,
            texto: t.texto.clone(),
            codigo: l.codigo.clone(),
        });
    DeHoy { filas, proximo }
}

// ----------------------------------------------------------- proxima clase

/// Una clase del horario, como la lee la app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clase {
    /// Los dias de la semana (0 lunes … 6 domingo).
    pub dias: Vec<u8>,
    /// Minuto del dia en que empieza y en que acaba (si acaba antes de
    /// empezar, cruza la medianoche).
    pub inicio: u32,
    pub fin: u32,
}

/// La clase que ensena «Próxima clase».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClaseALaVista {
    /// Su sitio en la lista de clases.
    pub indice: usize,
    /// Cuando empieza y acaba esta vez (ms locales).
    pub inicio: i64,
    pub fin: i64,
    /// Si ya empezo y no ha acabado.
    pub en_curso: bool,
}

/// El dia de la semana (0 lunes) de un dia desde 1970 (que fue jueves).
fn dia_de_la_semana(dia: i64) -> u8 {
    (dia + 3).rem_euclid(7) as u8
}

/// **La clase que importa ahora**: la que esta en marcha o, si no hay
/// ninguna, la proxima que empieza en los proximos `dias` dias. `None` sin
/// clases a la vista.
pub fn proxima_clase(clases: &[Clase], ahora: i64, dias: i64) -> Option<ClaseALaVista> {
    const MINUTO: i64 = 60_000;
    const DIA: i64 = 86_400_000;
    let hoy = ahora.div_euclid(DIA);
    let mut mejor: Option<ClaseALaVista> = None;
    for (i, c) in clases.iter().enumerate() {
        // Desde ayer: una clase que cruza la medianoche sigue a las 00:30.
        for d in hoy - 1..=hoy + dias {
            if !c.dias.contains(&dia_de_la_semana(d)) {
                continue;
            }
            let inicio = d * DIA + i64::from(c.inicio) * MINUTO;
            let fin_min = if c.fin > c.inicio {
                c.fin
            } else {
                c.fin + 24 * 60
            };
            let fin = d * DIA + i64::from(fin_min) * MINUTO;
            if fin <= ahora {
                continue;
            }
            let en_curso = inicio <= ahora;
            let candidata = ClaseALaVista {
                indice: i,
                inicio,
                fin,
                en_curso,
            };
            // La que esta en marcha gana; si no, la que empieza antes.
            let gana = match mejor {
                None => true,
                Some(m) => {
                    (en_curso && !m.en_curso) || (en_curso == m.en_curso && inicio < m.inicio)
                }
            };
            if gana {
                mejor = Some(candidata);
            }
            break;
        }
    }
    mejor
}

/// **Cuando hay que repintar** el widget de la clase (ms locales): al
/// empezar la proxima (pasa a «Ahora») o al acabar la que esta en marcha.
pub fn siguiente_cambio(c: Option<&ClaseALaVista>) -> Option<i64> {
    c.map(|c| if c.en_curso { c.fin } else { c.inicio })
}

/// Los minutos que faltan para que empiece (hacia arriba); 0 si ya empezo.
pub fn minutos_para_empezar(c: &ClaseALaVista, ahora: i64) -> i64 {
    const MINUTO: i64 = 60_000;
    if c.inicio <= ahora {
        0
    } else {
        (c.inicio - ahora + MINUTO - 1) / MINUTO
    }
}

/// **Cuando es la clase**, para la linea de debajo de su nombre: «Hasta las
/// 10:00» la que esta en marcha; «En 25 min» la que empieza en menos de dos
/// horas; y si no, «Hoy», «Mañana» o el dia de la semana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cuando {
    /// Acaba a ese minuto del dia.
    Hasta(u32),
    EnMinutos(i64),
    Hoy,
    Manana,
    /// El dia de la semana (0 lunes … 6 domingo).
    Dia(u8),
}

/// El [`Cuando`] de una clase a la vista (`fin` es el minuto del dia en que
/// acaba, el de su linea del horario).
pub fn cuando_de_clase(c: &ClaseALaVista, fin: u32, ahora: i64) -> Cuando {
    const DIA: i64 = 86_400_000;
    if c.en_curso {
        return Cuando::Hasta(fin);
    }
    let faltan = minutos_para_empezar(c, ahora);
    if faltan <= 120 {
        return Cuando::EnMinutos(faltan);
    }
    let dia = c.inicio.div_euclid(DIA);
    match dia - ahora.div_euclid(DIA) {
        0 => Cuando::Hoy,
        1 => Cuando::Manana,
        _ => Cuando::Dia(dia_de_la_semana(dia)),
    }
}

/// «8:00–10:00»: el tramo de una clase.
pub fn tramo(inicio: u32, fin: u32) -> String {
    format!(
        "{}:{:02}–{}:{:02}",
        inicio / 60,
        inicio % 60,
        fin / 60,
        fin % 60
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::fecha_y_hora::{dia_de, en};

    /// El sabado 21 de noviembre de 2026 a las 10:30.
    fn ahora() -> i64 {
        en(dia_de(2026, 11, 21), 10, 30)
    }

    fn m(d: u32, h: u32, min: u32) -> i64 {
        en(dia_de(2026, 11, d), h, min)
    }

    fn tarea(indice: usize, texto: &str, hecha: bool, hora: Option<i64>) -> Tarea {
        Tarea {
            indice,
            texto: texto.into(),
            hecha,
            hora,
            llama: false,
        }
    }

    fn obra() -> Lista {
        Lista {
            codigo: "m-obra".into(),
            titulo: "Pendientes".into(),
            chat: "Obra".into(),
            guardados: false,
            tareas: vec![
                tarea(0, "revisar puntales", false, None),
                tarea(1, "pedir yeso", true, None),
                tarea(2, "llamar al arquitecto", false, Some(m(21, 18, 0))),
            ],
        }
    }

    fn inbox() -> Lista {
        Lista {
            codigo: "m-inbox".into(),
            titulo: "Inbox".into(),
            chat: "Mensajes guardados".into(),
            guardados: true,
            tareas: vec![
                tarea(0, "comprar pan", false, Some(m(20, 9, 0))),
                tarea(1, "sin hora", false, None),
            ],
        }
    }

    fn geo() -> Lista {
        Lista {
            codigo: "m-geo".into(),
            titulo: "Geometría".into(),
            chat: "Asignaturas".into(),
            guardados: false,
            tareas: vec![
                tarea(0, "entregar lámina", false, Some(m(23, 8, 0))),
                tarea(1, "repasar", true, None),
            ],
        }
    }

    fn corta(ms: i64) -> String {
        crate::fecha_y_hora::hora(ms)
    }

    #[test]
    fn solo_salen_las_tareas_pendientes_del_grupo_elegido() {
        let e = estado_de_lista(
            &[inbox(), obra(), geo()],
            Some("m-obra"),
            Some("Pendientes"),
            &corta,
            MAX_FILAS,
        );
        let EstadoDeLista::Viva {
            titulo,
            filas,
            pendientes,
            ..
        } = e
        else {
            panic!("{e:?}");
        };
        assert_eq!(titulo, "Pendientes");
        assert_eq!(pendientes, 2);
        assert_eq!(
            filas.iter().map(|f| f.texto.as_str()).collect::<Vec<_>>(),
            ["revisar puntales", "llamar al arquitecto"]
        );
        assert!(filas.iter().all(|f| f.codigo == "m-obra"));
        // Sin el nombre de la lista en cada fila: solo la hora, si la lleva.
        assert_eq!(filas[1].detalle, "⏰ 18:00");
        assert_eq!(filas[0].detalle, "");
    }

    #[test]
    fn si_el_grupo_se_borra_lo_dice_con_su_nombre_y_no_ensena_otra_lista() {
        assert_eq!(
            estado_de_lista(
                &[inbox(), geo()],
                Some("m-obra"),
                Some("Pendientes"),
                &corta,
                9
            ),
            EstadoDeLista::Borrada(Some("Pendientes".into()))
        );
        assert_eq!(
            estado_de_lista(&[inbox()], None, None, &corta, 9),
            EstadoDeLista::SinElegir
        );
        assert_eq!(
            estado_de_lista(&[inbox()], Some("  "), None, &corta, 9),
            EstadoDeLista::SinElegir
        );
    }

    #[test]
    fn las_listas_para_elegir_con_lo_pendiente_delante() {
        let vacia = Lista {
            codigo: "m-casa".into(),
            titulo: "Hecho todo".into(),
            chat: "Casa".into(),
            guardados: false,
            tareas: vec![tarea(0, "nada", true, None)],
        };
        let v = listas_para_elegir(&[vacia, obra(), inbox()]);
        assert_eq!(
            v.iter().map(|l| l.codigo.as_str()).collect::<Vec<_>>(),
            ["m-obra", "m-inbox", "m-casa"]
        );
        assert_eq!(v[0].chat, "Obra");
        assert_eq!(v[2].pendientes, 0);
    }

    #[test]
    fn hoy_lo_que_suena_hoy_y_lo_atrasado_por_hora_y_el_proximo_recordatorio() {
        let listas = [obra(), inbox(), geo()];
        let h = de_hoy(&listas, ahora(), &corta, "Tareas", MAX_FILAS);
        // Lo atrasado (ayer a las 9) antes que lo de esta tarde; lo del lunes
        // no es de hoy.
        assert_eq!(
            h.filas.iter().map(|f| f.texto.as_str()).collect::<Vec<_>>(),
            ["comprar pan", "llamar al arquitecto"]
        );
        assert_eq!(h.filas[0].detalle, "⏰ 9:00 · Inbox");
        assert_eq!(h.filas[1].detalle, "⏰ 18:00 · Pendientes · Obra");
        assert_eq!(
            h.proximo,
            Some(Proximo {
                cuando: m(21, 18, 0),
                texto: "llamar al arquitecto".into(),
                codigo: "m-obra".into()
            })
        );
        // Pasadas las 18:00, el proximo es el del lunes y lo de las 18:00
        // sigue (atrasado) en la lista.
        let noche = de_hoy(&listas, m(21, 20, 0), &corta, "Tareas", MAX_FILAS);
        assert_eq!(
            noche.proximo.map(|p| p.texto),
            Some("entregar lámina".into())
        );
        assert_eq!(noche.filas.len(), 2);
        let nada = de_hoy(&[], ahora(), &corta, "Tareas", MAX_FILAS);
        assert!(nada.filas.is_empty() && nada.proximo.is_none());
        // Una que llama lleva el telefono delante.
        let mut llama = obra();
        llama.tareas[2].llama = true;
        let h = de_hoy(&[llama], ahora(), &corta, "Tareas", MAX_FILAS);
        assert_eq!(h.filas[0].detalle, "📞 ⏰ 18:00 · Pendientes · Obra");
    }

    #[test]
    fn donde_de_una_lista_sin_nombre_dice_tareas() {
        let mut l = obra();
        l.titulo = String::new();
        assert_eq!(donde_de(&l, "Tareas"), "Tareas · Obra");
        assert_eq!(titulo_de(&l), "Obra");
    }

    fn semana() -> Vec<Clase> {
        vec![
            // Lunes y miercoles de 8 a 10; sabado de 10 a 12.
            Clase {
                dias: vec![0, 2],
                inicio: 8 * 60,
                fin: 10 * 60,
            },
            Clase {
                dias: vec![5],
                inicio: 10 * 60,
                fin: 12 * 60,
            },
        ]
    }

    #[test]
    fn la_clase_en_marcha_o_la_siguiente() {
        let s = semana();
        let en_curso = proxima_clase(&s, m(21, 10, 30), 7).unwrap();
        assert_eq!(en_curso.indice, 1);
        assert!(en_curso.en_curso);
        assert_eq!(siguiente_cambio(Some(&en_curso)), Some(m(21, 12, 0)));
        // Acabada la del sabado, la siguiente es la del lunes.
        let luego = proxima_clase(&s, m(21, 12, 0), 7).unwrap();
        assert_eq!(luego.indice, 0);
        assert!(!luego.en_curso);
        assert_eq!(luego.inicio, m(23, 8, 0));
        assert_eq!(siguiente_cambio(Some(&luego)), Some(m(23, 8, 0)));
        // El lunes a las 7:35 faltan 25 minutos.
        assert_eq!(minutos_para_empezar(&luego, m(23, 7, 35)), 25);
        assert_eq!(proxima_clase(&[], m(21, 10, 0), 7), None);
        assert_eq!(siguiente_cambio(None), None);
    }

    #[test]
    fn cuando_es_la_clase_dicho_corto() {
        let s = semana();
        let en_curso = proxima_clase(&s, m(21, 10, 30), 7).unwrap();
        assert_eq!(
            cuando_de_clase(&en_curso, 12 * 60, m(21, 10, 30)),
            Cuando::Hasta(720)
        );
        let lunes = proxima_clase(&s, m(21, 12, 0), 7).unwrap();
        // El sabado a mediodia, el lunes es «lunes»; el domingo, «mañana»; el
        // lunes a las 6, «hoy»; a las 7:35, «en 25 min».
        assert_eq!(cuando_de_clase(&lunes, 600, m(21, 12, 0)), Cuando::Dia(0));
        assert_eq!(cuando_de_clase(&lunes, 600, m(22, 12, 0)), Cuando::Manana);
        assert_eq!(cuando_de_clase(&lunes, 600, m(23, 5, 0)), Cuando::Hoy);
        assert_eq!(
            cuando_de_clase(&lunes, 600, m(23, 7, 35)),
            Cuando::EnMinutos(25)
        );
        assert_eq!(tramo(8 * 60, 10 * 60 + 5), "8:00–10:05");
    }

    #[test]
    fn una_clase_que_cruza_la_medianoche_sigue_en_marcha() {
        // El viernes de 23:00 a 1:00: el sabado a las 0:30 sigue.
        let tarde = [Clase {
            dias: vec![4],
            inicio: 23 * 60,
            fin: 60,
        }];
        let c = proxima_clase(&tarde, m(21, 0, 30), 7).unwrap();
        assert!(c.en_curso);
        assert_eq!(c.fin, m(21, 1, 0));
    }
}
