//! **Programadas: lo que va a sonar de las tareas, junto** (Android
//! `9605801d`/`569be99c`, 8-dic-2026, `TareasProgramadas.kt`; el usuario:
//! «al tocar la campana, todas las tareas programadas: con recordatorio,
//! llamada o hora, de todas las listas»). Lo ensena la campana de Tareas.
//!
//! Nada se guarda aparte: la ventana de Tareas lee sus listas, da aqui cada
//! tarea **o subtarea** pendiente con su `⏰` ([`Programada`]) y esto las
//! ordena y agrupa:
//!
//! - **Orden cronologico**, agrupado por dia: «Hoy», «Mañana» y luego cada
//!   fecha ([`Grupo`]).
//! - **Las vencidas** (sin hacer y con la hora pasada: el equipo apagado, o
//!   se pospuso sin querer) **arriba, en su grupo** «Vencidas»: son lo unico
//!   que pide hacer algo ya, y mezcladas en «Hoy» se perderian entre lo que
//!   aun no ha sonado; las de dias pasados ni tendrian grupo.
//!
//! Y [`con_hora_en`] cambia (o quita) la hora de una linea concreta de la
//! lista, tarea o subtarea, sin tocar otra.

use crate::mini;

/// Como avisa: con la tarjeta (notificacion), llamando o llamando con la
/// grabacion de la tarea (Android 0.280, «llamada con tu voz»).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Recordatorio,
    Llamada,
    Voz,
}

/// Una tarea (o subtarea) pendiente con hora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Programada {
    /// Su lista en la ventana que la ensena (su sitio en su vector).
    pub lista: usize,
    /// Su linea del documento y lo que decia, para cambiarla sin tocar otra.
    pub indice: usize,
    pub crudo: String,
    /// Lo que se ensena: el titulo limpio.
    pub texto: String,
    /// La hora a la que suena, en milisegundos **locales**.
    pub hora: i64,
    pub tipo: Tipo,
    /// Si es una subtarea (va dentro de la tarjeta de su tarea).
    pub subtarea: bool,
}

/// Los grupos, en el orden en que salen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grupo {
    Vencidas,
    Hoy,
    Manana,
    /// Otro dia (dias desde el 1-ene-1970).
    OtroDia(i64),
}

/// Un grupo y lo suyo, en orden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seccion {
    pub grupo: Grupo,
    pub filas: Vec<Programada>,
}

const DIA: i64 = 86_400_000;

/// **Lo programado, en secciones**: primero las vencidas (la hora ya paso a
/// `ahora_local`) y luego cada dia, todo de la mas temprana a la mas tarde
/// (a igual hora, por su texto).
pub fn secciones(mut todas: Vec<Programada>, ahora_local: i64) -> Vec<Seccion> {
    todas.sort_by(|a, b| a.hora.cmp(&b.hora).then_with(|| a.texto.cmp(&b.texto)));
    let hoy = ahora_local.div_euclid(DIA);
    let (vencidas, futuras): (Vec<_>, Vec<_>) =
        todas.into_iter().partition(|p| p.hora < ahora_local);
    let mut v = Vec::new();
    if !vencidas.is_empty() {
        v.push(Seccion {
            grupo: Grupo::Vencidas,
            filas: vencidas,
        });
    }
    for p in futuras {
        let dia = p.hora.div_euclid(DIA);
        let grupo = match dia - hoy {
            0 => Grupo::Hoy,
            1 => Grupo::Manana,
            _ => Grupo::OtroDia(dia),
        };
        match v.last_mut() {
            Some(s) if s.grupo == grupo => s.filas.push(p),
            _ => v.push(Seccion {
                grupo,
                filas: vec![p],
            }),
        }
    }
    v
}

/// Cuantas hay en total.
pub fn cuantas(secciones: &[Seccion]) -> usize {
    secciones.iter().map(|s| s.filas.len()).sum()
}

/// Si una programada esta vencida a `ahora_local`.
pub fn vencida(p: &Programada, ahora_local: i64) -> bool {
    p.hora < ahora_local
}

/// El dia de la semana del dia `dias` (desde el 1-ene-1970, que fue jueves):
/// 0 lunes … 6 domingo, el orden de las claves `galeria-dia-N`.
pub fn dia_de_la_semana(dias: i64) -> usize {
    (dias + 3).rem_euclid(7) as usize
}

/// **La linea `indice` (que decia `crudo`) con otro texto a la vista**: el
/// que da `nuevo` a partir del que tenia sin su fecha de creacion, que se
/// conserva (`mini::renombrar`). Vale para tareas y subtareas, y su nivel no
/// cambia. `None` si la lista cambio (la linea ya no dice eso) o si no hay
/// nada que cambiar.
pub fn con_hora_en(
    documento: &str,
    indice: usize,
    crudo: &str,
    nuevo: &dyn Fn(&str) -> String,
) -> Option<String> {
    let tareas = mini::leer_tareas(documento);
    if tareas.get(indice)?.texto != crudo {
        return None;
    }
    let visible = nuevo(mini::partir(crudo).0);
    let cambiado = mini::renombrar(documento, indice, &visible);
    (cambiado != documento).then_some(cambiado)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El 8-dic-2026 a las 12:30, en milisegundos locales.
    fn momento(dia_del_mes: i64, hora: i64, minuto: i64) -> i64 {
        let dias = mini::Fecha {
            anio: 2026,
            mes: 12,
            dia: dia_del_mes as u8,
        }
        .dias();
        (dias * 1440 + hora * 60 + minuto) * 60_000
    }

    fn p(texto: &str, hora: i64, subtarea: bool) -> Programada {
        Programada {
            lista: 0,
            indice: 0,
            crudo: texto.into(),
            texto: texto.into(),
            hora,
            tipo: Tipo::Recordatorio,
            subtarea,
        }
    }

    #[test]
    fn ordenadas_por_dia_y_hora_con_las_vencidas_arriba() {
        let ahora = momento(8, 12, 30);
        let ss = secciones(
            vec![
                p("Llamar al fontanero", momento(15, 10, 0), false),
                p("Imprimir la memoria", momento(8, 18, 0), true),
                p("Entregar la práctica 4", momento(9, 9, 0), false),
                p("Repasar el tema 2", momento(7, 20, 0), false),
                p("Regar las plantas", momento(8, 13, 0), false),
            ],
            ahora,
        );
        let grupos: Vec<Grupo> = ss.iter().map(|s| s.grupo).collect();
        let dia_15 = momento(15, 0, 0).div_euclid(DIA);
        assert_eq!(
            grupos,
            [
                Grupo::Vencidas,
                Grupo::Hoy,
                Grupo::Manana,
                Grupo::OtroDia(dia_15)
            ]
        );
        let textos =
            |i: usize| -> Vec<&str> { ss[i].filas.iter().map(|p| p.texto.as_str()).collect() };
        assert_eq!(textos(0), ["Repasar el tema 2"]);
        assert!(vencida(&ss[0].filas[0], ahora));
        // Hoy, por hora: la de las 13:00 antes que la subtarea de las 18:00.
        assert_eq!(textos(1), ["Regar las plantas", "Imprimir la memoria"]);
        assert!(ss[1].filas[1].subtarea);
        assert!(!vencida(&ss[1].filas[0], ahora));
        assert_eq!(textos(2), ["Entregar la práctica 4"]);
        assert_eq!(textos(3), ["Llamar al fontanero"]);
        assert_eq!(cuantas(&ss), 5);
    }

    #[test]
    fn sin_nada_programado_no_hay_secciones() {
        assert!(secciones(Vec::new(), momento(8, 12, 30)).is_empty());
        // Caso limite: justo a la hora ya no esta vencida; un minuto antes, si.
        let ahora = momento(8, 12, 30);
        assert_eq!(
            secciones(vec![p("A", ahora, false)], ahora)[0].grupo,
            Grupo::Hoy
        );
        let ss = secciones(vec![p("A", ahora - 60_000, false)], ahora);
        assert_eq!(ss[0].grupo, Grupo::Vencidas);
    }

    #[test]
    fn el_dia_de_la_semana_empieza_en_lunes() {
        // El 1-ene-1970 fue jueves; el 8-dic-2026, martes; el 13, domingo.
        assert_eq!(dia_de_la_semana(0), 3);
        assert_eq!(dia_de_la_semana(momento(8, 0, 0).div_euclid(DIA)), 1);
        assert_eq!(dia_de_la_semana(momento(13, 0, 0).div_euclid(DIA)), 6);
        assert_eq!(dia_de_la_semana(-1), 2);
    }

    #[test]
    fn cambiar_la_hora_de_una_subtarea_sin_tocar_otra() {
        let doc = "# Universidad\n\n- [ ] Entregar ⏰ 9 ➕ 2026-12-02\n  - [ ] Imprimir ⏰ 8\n";
        let poner = |h: &'static str| {
            move |v: &str| format!("{} ⏰ {h}", v.split(" ⏰").next().unwrap_or(v))
        };
        let nuevo = con_hora_en(doc, 1, "Imprimir ⏰ 8", &poner("10")).unwrap();
        let t = mini::leer_tareas(&nuevo);
        assert_eq!(t[1].texto, "Imprimir ⏰ 10");
        assert_eq!(t[1].nivel, 1);
        assert_eq!(
            t[0].texto, "Entregar ⏰ 9 ➕ 2026-12-02",
            "la otra no cambia"
        );
        // En una tarea, su fecha de creacion se conserva.
        let nuevo = con_hora_en(doc, 0, "Entregar ⏰ 9 ➕ 2026-12-02", &poner("11")).unwrap();
        assert_eq!(
            mini::leer_tareas(&nuevo)[0].texto,
            "Entregar ⏰ 11 ➕ 2026-12-02"
        );
        // Caso negativo: si la lista cambio, nada.
        assert_eq!(con_hora_en(doc, 1, "otra cosa", &poner("10")), None);
        assert_eq!(con_hora_en(doc, 7, "Imprimir ⏰ 8", &poner("10")), None);
    }
}
