//! **Todo lo que va a sonar, junto** (Android `46c5bec7`,
//! `ProximosRecordatorios.kt`; el usuario: «todo lo de recordatorios
//! agrupado con Tareas, Horario y Calendario, porque son el mismo
//! concepto»). Lo ensena la campana de Tareas.
//!
//! No hay una lista aparte que se pueda desordenar: se lee de lo que ya hay
//! — los mensajes con hora (`recuerdaEn`: una nota de voz con hora **es** un
//! recordatorio de llamada) y las tareas con `⏰` (tambien las subtareas).

use crate::cuaderno::{Clase, Mensaje};
use crate::mini;

/// De que es un recordatorio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Llamada,
    Tarea,
    Mensaje,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proximo {
    pub tipo: Tipo,
    pub titulo: String,
    /// Cuando suena, en milisegundos UTC.
    pub cuando: i64,
    /// El `id` del mensaje que lo lleva (la nota o la lista).
    pub mensaje: String,
    /// Para las tareas: su texto crudo, para buscarla en el tablero.
    pub crudo: Option<String>,
}

/// Lo que aun no ha sonado de `mensajes`, del mas proximo al mas lejano.
///
/// - `ahora_utc`: el instante de ahora, en UTC.
/// - `hora_de_tarea`: la hora local de la marca `⏰` de un texto de tarea
///   (la lee la ventana de Tareas, que es la que la escribe).
/// - `de_local_a_utc`: pasa esa hora local a UTC.
/// - `legible`: lo que se ensena de una tarea (sin fecha, hora ni fotos).
pub fn de(
    mensajes: &[Mensaje],
    ahora_utc: i64,
    hora_de_tarea: &dyn Fn(&str) -> Option<i64>,
    de_local_a_utc: &dyn Fn(i64) -> i64,
    legible: &dyn Fn(&str) -> String,
) -> Vec<Proximo> {
    let mut v = Vec::new();
    for m in mensajes.iter().filter(|m| !m.en_buzon) {
        if let Some(r) = m.resto.get("recuerdaEn").and_then(|v| v.as_i64())
            && r > ahora_utc
        {
            let nombre = m.nombre.strip_suffix(".m4a").unwrap_or(&m.nombre).trim();
            let titulo = if nombre.is_empty() {
                m.texto.lines().next().unwrap_or("").to_string()
            } else {
                nombre.to_string()
            };
            let tipo = if m.clase == Some(Clase::Voz) {
                Tipo::Llamada
            } else {
                Tipo::Mensaje
            };
            v.push(Proximo {
                tipo,
                titulo: titulo.chars().take(80).collect(),
                cuando: r,
                mensaje: m.id.clone(),
                crudo: None,
            });
        }
        if m.clase == Some(Clase::MiniApp) && m.miniapp.as_deref() == Some(mini::TAREAS) {
            for t in mini::leer_tareas(&m.texto).iter().filter(|t| !t.hecha) {
                let Some(local) = hora_de_tarea(&t.texto) else {
                    continue;
                };
                let cuando = de_local_a_utc(local);
                if cuando > ahora_utc {
                    v.push(Proximo {
                        tipo: Tipo::Tarea,
                        titulo: legible(&t.texto),
                        cuando,
                        mensaje: m.id.clone(),
                        crudo: Some(t.texto.clone()),
                    });
                }
            }
        }
    }
    v.sort_by(|a, b| {
        a.cuando
            .cmp(&b.cuando)
            .then_with(|| a.titulo.cmp(&b.titulo))
    });
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hora(texto: &str) -> Option<i64> {
        // «… ⏰ 120»: la hora local en minutos, para la prueba.
        texto
            .split_once('⏰')
            .and_then(|(_, h)| h.trim().parse::<i64>().ok())
            .map(|m| m * 60_000)
    }

    fn legible(texto: &str) -> String {
        texto.split('⏰').next().unwrap_or("").trim().to_string()
    }

    #[test]
    fn junta_llamadas_avisos_y_tareas_con_hora_del_mas_cercano_al_mas_lejano() {
        let ahora = 60 * 60_000;
        let lista = Mensaje {
            id: "uni".into(),
            clase: Some(Clase::MiniApp),
            miniapp: Some(mini::TAREAS.into()),
            texto: "# Uni\n\n- [ ] Entregar avance ⏰ 180\n  - [ ] Imprimir ⏰ 120\n- [x] Hecha ⏰ 180\n- [ ] Pasada ⏰ 30"
                .into(),
            ..Default::default()
        };
        let mut voz = Mensaje {
            id: "v".into(),
            clase: Some(Clase::Voz),
            nombre: "Llamar a mamá.m4a".into(),
            ..Default::default()
        };
        voz.resto
            .insert("recuerdaEn".into(), (ahora + 30 * 60_000).into());
        let mut nota = Mensaje {
            id: "n".into(),
            clase: Some(Clase::Nota),
            texto: "Pagar la luz\nantes del 10".into(),
            ..Default::default()
        };
        nota.resto
            .insert("recuerdaEn".into(), (ahora + 300 * 60_000).into());
        let mut pasada = voz.clone();
        pasada.id = "p".into();
        pasada.resto.insert("recuerdaEn".into(), (ahora - 1).into());
        let mut en_buzon = voz.clone();
        en_buzon.id = "b".into();
        en_buzon.en_buzon = true;
        let p = de(
            &[lista, voz, nota, pasada, en_buzon],
            ahora,
            &hora,
            &|l| l,
            &legible,
        );
        assert_eq!(
            p.iter()
                .map(|p| (p.tipo, p.titulo.as_str()))
                .collect::<Vec<_>>(),
            [
                (Tipo::Llamada, "Llamar a mamá"),
                (Tipo::Tarea, "Imprimir"),
                (Tipo::Tarea, "Entregar avance"),
                (Tipo::Mensaje, "Pagar la luz"),
            ]
        );
        assert_eq!(p[1].crudo.as_deref(), Some("Imprimir ⏰ 120"));
        assert_eq!(p[0].mensaje, "v");
    }
}
