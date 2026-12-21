//! **Subtareas que acotan una tarea grande** (Android `46c5bec7`, 6-dic-2026,
//! el usuario: «Hacer mi tesis» es la cabecera y dentro voy acotando:
//! «Proyecto de tesis» → «Problema», «Hipótesis», «Objetivos»…). Es
//! `mini/Subtareas.kt` del movil, funcion por funcion.
//!
//! ## El formato: la sangria de Markdown, nada nuevo
//!
//! ```text
//! - [ ] Hacer mi tesis ➕ 2026-12-06
//!   - [ ] Proyecto de tesis
//!     - [x] Problema
//!     - [ ] Hipótesis
//!   - [ ] Marco teórico
//! ```
//!
//! Es la lista anidada de GitHub y Obsidian; [`super::leer_tareas`] la lee
//! con su [`Tarea::nivel`] y [`super::escribir_tareas`] la escribe igual,
//! dos espacios por nivel. Asi:
//!
//! - **Viaja sola**: la sincronizacion lleva el texto del mensaje tal cual
//!   (como la `➕` y la `⏰`).
//! - **Los clientes viejos no se rompen**: ya aceptaban blancos delante de la
//!   casilla y leen cada subtarea como una tarea mas, con su texto y su
//!   estado. Si uno viejo reescribe la lista, la sangria se pierde (quedan
//!   todas al mismo nivel) pero no se pierde ningun texto ni ninguna marca.
//! - **Migracion sin perdida**: una lista de antes no tiene sangria y se lee
//!   entera a nivel 0.
//!
//! ## Bloques
//!
//! Una tarea y sus subtareas (las de detras con mas nivel) forman su
//! **bloque**: se mueve, se quita y se repone entero. Todo devuelve una lista
//! nueva.

use super::{MAXIMO_NIVEL, Tarea, saneado};

/// Donde acaba (sin incluirla) el bloque de la tarea `i`: la primera de
/// detras con su nivel o menos.
pub fn fin(tareas: &[Tarea], i: usize) -> usize {
    let Some(t) = tareas.get(i) else {
        return i;
    };
    let mut j = i + 1;
    while j < tareas.len() && tareas[j].nivel > t.nivel {
        j += 1;
    }
    j
}

/// La tarea `i` con todas sus subtareas, en orden.
pub fn bloque(tareas: &[Tarea], i: usize) -> &[Tarea] {
    if i >= tareas.len() {
        return &[];
    }
    &tareas[i..fin(tareas, i)]
}

/// Las subtareas directas de `i` (un nivel mas), por su numero en la lista.
pub fn hijas(tareas: &[Tarea], i: usize) -> Vec<usize> {
    let Some(t) = tareas.get(i) else {
        return Vec::new();
    };
    (i + 1..fin(tareas, i))
        .filter(|&k| tareas[k].nivel == t.nivel + 1)
        .collect()
}

/// La tarea de la que cuelga `i` (la de delante con un nivel menos), o
/// `None` si es una cabecera.
pub fn madre(tareas: &[Tarea], i: usize) -> Option<usize> {
    let t = tareas.get(i)?;
    if t.nivel == 0 {
        return None;
    }
    (0..i).rev().find(|&k| tareas[k].nivel < t.nivel)
}

/// **El progreso de `i`**: cuantas de sus subtareas (de todos los niveles)
/// estan hechas, y cuantas hay. `(0, 0)` si no tiene: entonces no se ensena
/// nada.
pub fn progreso(tareas: &[Tarea], i: usize) -> (usize, usize) {
    if i >= tareas.len() {
        return (0, 0);
    }
    let dentro = &tareas[i + 1..fin(tareas, i)];
    (dentro.iter().filter(|t| t.hecha).count(), dentro.len())
}

/// **Anade una subtarea dentro de `madre`**, al final de su bloque (detras
/// de sus subtareas), con un nivel mas. Sin fecha: la lleva la cabecera, y
/// asi el texto queda limpio tambien en un cliente viejo. Lo vacio no entra;
/// dentro de una del ultimo nivel ([`MAXIMO_NIVEL`]) va a su mismo nivel,
/// detras de ella.
pub fn anadir(tareas: &[Tarea], madre: usize, texto: &str) -> Vec<Tarea> {
    let Some(m) = tareas.get(madre) else {
        return tareas.to_vec();
    };
    let limpio = saneado(texto);
    if limpio.is_empty() {
        return tareas.to_vec();
    }
    let nivel = (m.nivel + 1).min(MAXIMO_NIVEL);
    let mut v = tareas.to_vec();
    v.insert(
        fin(tareas, madre),
        Tarea {
            texto: limpio,
            hecha: false,
            nivel,
            marca: None,
        },
    );
    v
}

/// Quita la tarea `i` con todas sus subtareas.
pub fn borrar(tareas: &[Tarea], i: usize) -> Vec<Tarea> {
    if i >= tareas.len() {
        return tareas.to_vec();
    }
    let f = fin(tareas, i);
    tareas[..i].iter().chain(&tareas[f..]).cloned().collect()
}

/// «Deshacer» de [`borrar`]: el bloque vuelve a `i` (o al final, si la lista
/// se acorto). Si `i` cae dentro de un bloque ajeno (la lista cambio entre
/// medias) y lo que vuelve es una cabecera, se pone detras de el: no se
/// queda una tarea ajena colgando de la devuelta.
pub fn reponer(tareas: &[Tarea], i: usize, bloque: &[Tarea]) -> Vec<Tarea> {
    let mut donde = i.min(tareas.len());
    if bloque.first().is_some_and(|t| t.nivel == 0) {
        while donde < tareas.len() && tareas[donde].nivel > 0 {
            donde += 1;
        }
    }
    let mut v = tareas[..donde].to_vec();
    v.extend_from_slice(bloque);
    v.extend_from_slice(&tareas[donde..]);
    v
}

/// **Sube o baja** la tarea `i` (con su bloque) un puesto **entre sus
/// hermanas** (las de su nivel y su misma madre). En el borde no hace nada:
/// no se sale de su tarea.
pub fn mover(tareas: &[Tarea], i: usize, arriba: bool) -> Vec<Tarea> {
    let Some(t) = tareas.get(i) else {
        return tareas.to_vec();
    };
    let hermanas: Vec<usize> = match madre(tareas, i) {
        Some(m) => hijas(tareas, m),
        None if t.nivel == 0 => (0..tareas.len())
            .filter(|&k| tareas[k].nivel == 0)
            .collect(),
        None => return tareas.to_vec(),
    };
    let Some(k) = hermanas.iter().position(|&h| h == i) else {
        return tareas.to_vec();
    };
    let otra = if arriba {
        k.checked_sub(1).and_then(|j| hermanas.get(j))
    } else {
        hermanas.get(k + 1)
    };
    let Some(&otra) = otra else {
        return tareas.to_vec();
    };
    let (a, b) = if arriba { (otra, i) } else { (i, otra) };
    let fin_b = fin(tareas, b);
    let mut v = tareas[..a].to_vec();
    v.extend_from_slice(&tareas[b..fin_b]);
    v.extend_from_slice(&tareas[a..b]);
    v.extend_from_slice(&tareas[fin_b..]);
    v
}

/// El bloque de una tarea que pasa a otra lista (o a otro sitio): sus
/// niveles **relativos**, con la cabecera a `nivel` (0 al pasar a otra
/// lista).
pub fn anivelar(bloque: &[Tarea], nivel: u8) -> Vec<Tarea> {
    let Some(base) = bloque.first().map(|t| t.nivel) else {
        return Vec::new();
    };
    bloque
        .iter()
        .map(|t| Tarea {
            nivel: (i16::from(t.nivel) - i16::from(base) + i16::from(nivel))
                .clamp(0, i16::from(MAXIMO_NIVEL)) as u8,
            ..t.clone()
        })
        .collect()
}

/// «2/5» del progreso, o `None` si no tiene subtareas.
pub fn texto_de_progreso((hechas, de): (usize, usize)) -> Option<String> {
    (de > 0).then(|| format!("{hechas}/{de}"))
}

// ---- Sobre el documento entero ------------------------------------------
//
// Lo que hacen los botones de una subtarea. Como al marcar una tarea, antes
// se comprueba que la linea `indice` sigue diciendo `crudo` (la lista pudo
// cambiar en el movil o en el chat desde que se pinto): si no, `None` y no
// se toca nada.

/// El documento reescrito con `cambio` aplicado a sus tareas, si la linea
/// `indice` sigue siendo `crudo`.
fn sobre(
    documento: &str,
    indice: usize,
    crudo: &str,
    cambio: impl FnOnce(&[Tarea]) -> Vec<Tarea>,
) -> Option<String> {
    let tareas = super::leer_tareas(documento);
    if tareas.get(indice)?.texto != crudo {
        return None;
    }
    Some(super::escribir_tareas(
        &super::titulo(documento),
        &cambio(&tareas),
    ))
}

/// Anade la subtarea `texto` dentro de la tarea (o subtarea) de la linea
/// `madre`, que decia `crudo_de_madre`. `None` tambien si `texto` no dice
/// nada.
pub fn anadir_en(
    documento: &str,
    madre: usize,
    crudo_de_madre: &str,
    texto: &str,
) -> Option<String> {
    if saneado(texto).is_empty() {
        return None;
    }
    sobre(documento, madre, crudo_de_madre, |t| {
        anadir(t, madre, texto)
    })
}

/// La subtarea de la linea `indice` hecha o pendiente.
pub fn marcar_en(documento: &str, indice: usize, crudo: &str, hecha: bool) -> Option<String> {
    sobre(documento, indice, crudo, |t| {
        let mut v = t.to_vec();
        v[indice].hecha = hecha;
        v
    })
}

/// Sube o baja la subtarea de la linea `indice` (con las suyas) entre sus
/// hermanas.
pub fn mover_en(documento: &str, indice: usize, crudo: &str, arriba: bool) -> Option<String> {
    sobre(documento, indice, crudo, |t| mover(t, indice, arriba))
}

/// Quita la subtarea de la linea `indice` con las suyas.
pub fn quitar_en(documento: &str, indice: usize, crudo: &str) -> Option<String> {
    sobre(documento, indice, crudo, |t| borrar(t, indice))
}

#[cfg(test)]
mod pruebas {
    use super::super::{escribir_tareas, leer_tareas, quitar};
    use super::*;

    const TESIS: &str = "# Universidad\n\n\
        - [ ] Hacer mi tesis ➕ 2026-12-06\n\
        \x20 - [ ] Proyecto de tesis\n\
        \x20   - [x] Problema\n\
        \x20   - [ ] Hipótesis\n\
        \x20   - [ ] Objetivos\n\
        \x20 - [ ] Marco teórico\n\
        - [ ] Pagar la matrícula ➕ 2026-12-01";

    fn niveles(t: &[Tarea]) -> Vec<u8> {
        t.iter().map(|t| t.nivel).collect()
    }

    fn textos(t: &[Tarea]) -> Vec<&str> {
        t.iter().map(|t| t.texto.as_str()).collect()
    }

    #[test]
    fn se_lee_con_sus_niveles_y_se_escribe_igual() {
        let t = leer_tareas(TESIS);
        assert_eq!(niveles(&t), [0, 1, 2, 2, 2, 1, 0]);
        assert_eq!(escribir_tareas("Universidad", &t), TESIS);
    }

    #[test]
    fn una_lista_de_antes_se_lee_y_se_escribe_sin_cambiar_nada() {
        let vieja = "# Compra\n\n- [x] pan ➕ 2026-10-02\n- [ ] leche ➕ 2026-10-02\n- [ ] huevos";
        let t = leer_tareas(vieja);
        assert!(t.iter().all(|t| t.nivel == 0));
        assert_eq!(escribir_tareas("Compra", &t), vieja);
    }

    #[test]
    fn una_sangria_de_mas_no_deja_huerfanas_y_nunca_pasa_del_ultimo_nivel() {
        let raro = "- [ ] a\n          - [ ] b\n- [ ] c\n  - [ ] d\n    - [ ] e\n      - [ ] f\n        - [ ] g";
        assert_eq!(niveles(&leer_tareas(raro)), [0, 1, 0, 1, 2, 3, 3]);
        // La primera nunca es subtarea de nada.
        assert_eq!(niveles(&leer_tareas("    - [ ] sola")), [0]);
        // Un tabulador cuenta como cuatro blancos (dos niveles).
        assert_eq!(
            niveles(&leer_tareas("- [ ] a\n  - [ ] b\n\t- [ ] c")),
            [0, 1, 2]
        );
    }

    #[test]
    fn un_cliente_viejo_lee_cada_subtarea_sin_perder_textos_ni_marcas() {
        // Lo que leia el PC antes de las subtareas: cada casilla, sin nivel.
        let viejas: Vec<(String, bool)> = leer_tareas(TESIS)
            .into_iter()
            .map(|t| (t.texto, t.hecha))
            .collect();
        let a_mano: Vec<(String, bool)> = TESIS
            .lines()
            .filter_map(|l| {
                let r = l.trim_start().strip_prefix("- [")?;
                Some((r[3..].trim().to_string(), r.starts_with('x')))
            })
            .collect();
        assert_eq!(viejas, a_mano);
    }

    #[test]
    fn bloque_hijas_madre_y_progreso() {
        let t = leer_tareas(TESIS);
        assert_eq!(fin(&t, 0), 6);
        assert_eq!(fin(&t, 1), 5);
        assert_eq!(bloque(&t, 6).len(), 1);
        assert!(
            bloque(&t, 99).is_empty(),
            "caso negativo: fuera de la lista"
        );
        assert_eq!(hijas(&t, 0), [1, 5]);
        assert_eq!(hijas(&t, 1), [2, 3, 4]);
        assert_eq!(madre(&t, 3), Some(1));
        assert_eq!(madre(&t, 1), Some(0));
        assert_eq!(madre(&t, 0), None, "una cabecera no cuelga de nada");
        assert_eq!(progreso(&t, 0), (1, 5));
        assert_eq!(texto_de_progreso(progreso(&t, 0)).as_deref(), Some("1/5"));
        assert_eq!(progreso(&t, 6), (0, 0));
        assert_eq!(
            texto_de_progreso((0, 0)),
            None,
            "sin subtareas no se ensena"
        );
    }

    #[test]
    fn anadir_hasta_tres_niveles_y_ni_uno_mas() {
        let mut t = leer_tareas("- [ ] Hacer mi tesis\n- [ ] Pagar");
        t = anadir(&t, 0, "Proyecto de tesis");
        t = anadir(&t, 1, "Problema");
        t = anadir(&t, 1, "Hipótesis");
        t = anadir(&t, 2, "Pregunta");
        assert_eq!(
            textos(&t),
            [
                "Hacer mi tesis",
                "Proyecto de tesis",
                "Problema",
                "Pregunta",
                "Hipótesis",
                "Pagar"
            ]
        );
        assert_eq!(niveles(&t), [0, 1, 2, 3, 2, 0]);
        // Dentro de la del ultimo nivel va a su lado.
        let t2 = anadir(&t, 3, "Variables");
        assert_eq!(t2[4].texto, "Variables");
        assert_eq!(t2[4].nivel, 3);
        // Casos negativos: lo vacio no entra, ni una madre que no existe; y
        // una casilla pegada entra limpia y pendiente.
        assert_eq!(anadir(&t, 0, "   "), t);
        assert_eq!(anadir(&t, 99, "x"), t);
        let t3 = anadir(&t, 0, "- [x] ya");
        assert!(!t3[5].hecha && t3[5].texto == "ya");
    }

    #[test]
    fn mover_entre_hermanas_sin_salirse_de_su_tarea() {
        let t = leer_tareas(TESIS);
        // «Marco teórico» sube por encima de «Proyecto de tesis», que se
        // lleva lo suyo detras.
        let m = mover(&t, 5, true);
        assert_eq!(
            textos(&m),
            [
                "Hacer mi tesis ➕ 2026-12-06",
                "Marco teórico",
                "Proyecto de tesis",
                "Problema",
                "Hipótesis",
                "Objetivos",
                "Pagar la matrícula ➕ 2026-12-01"
            ]
        );
        assert_eq!(niveles(&m), [0, 1, 1, 2, 2, 2, 0]);
        // En el borde no hace nada.
        assert_eq!(mover(&t, 2, true), t);
        assert_eq!(mover(&t, 4, false), t);
        // Las cabeceras tambien, con su bloque.
        let c = mover(&t, 6, true);
        assert_eq!(c[0].texto, "Pagar la matrícula ➕ 2026-12-01");
        assert_eq!(c[1].texto, "Hacer mi tesis ➕ 2026-12-06");
        assert_eq!(c.len(), t.len());
    }

    #[test]
    fn quitar_se_lleva_el_bloque_y_reponer_lo_devuelve() {
        let t = leer_tareas(TESIS);
        let b = bloque(&t, 0).to_vec();
        let sin = borrar(&t, 0);
        assert_eq!(textos(&sin), ["Pagar la matrícula ➕ 2026-12-01"]);
        assert_eq!(reponer(&sin, 0, &b), t);
        // El documento entero, por `mini::quitar`.
        let d = quitar(TESIS, 1);
        assert_eq!(
            textos(&leer_tareas(&d)),
            [
                "Hacer mi tesis ➕ 2026-12-06",
                "Marco teórico",
                "Pagar la matrícula ➕ 2026-12-01"
            ]
        );
        // Una cabecera que vuelve a un sitio dentro de otro bloque se pone
        // detras de el.
        let otra = leer_tareas("- [ ] x\n  - [ ] x1\n  - [ ] x2");
        let r = reponer(&otra, 1, &[Tarea::nueva("y", false)]);
        assert_eq!(textos(&r), ["x", "x1", "x2", "y"]);
        // Y al final si la lista se acorto.
        assert_eq!(reponer(&[], 7, &b), b);
    }

    #[test]
    fn anadir_marcar_mover_y_quitar_sobre_el_documento() {
        let mut doc =
            "# Universidad\n\n- [ ] Hacer mi tesis ➕ 2026-12-06\n- [ ] Pagar la matrícula"
                .to_string();
        let crudo = "Hacer mi tesis ➕ 2026-12-06";
        doc = anadir_en(&doc, 0, crudo, "Proyecto de tesis").unwrap();
        doc = anadir_en(&doc, 1, "Proyecto de tesis", "Problema").unwrap();
        doc = anadir_en(&doc, 1, "Proyecto de tesis", "Hipótesis").unwrap();
        assert_eq!(
            doc,
            "# Universidad\n\n- [ ] Hacer mi tesis ➕ 2026-12-06\n  - [ ] Proyecto de tesis\n    - [ ] Problema\n    - [ ] Hipótesis\n- [ ] Pagar la matrícula"
        );
        // Marcar, y marcarla otra vez no cambia nada.
        let marcado = marcar_en(&doc, 3, "Hipótesis", true).unwrap();
        assert_eq!(progreso(&leer_tareas(&marcado), 0), (1, 3));
        assert_eq!(marcar_en(&marcado, 3, "Hipótesis", true).unwrap(), marcado);
        // Casos negativos: otra con ese numero ya no es ella, y lo vacio no
        // entra.
        assert_eq!(marcar_en(&doc, 3, "otra", true), None);
        assert_eq!(anadir_en(&doc, 0, crudo, "  "), None);
        assert_eq!(anadir_en(&doc, 0, "no es", "x"), None);
        // Subir «Hipótesis» por encima de «Problema»; en el borde, igual.
        let subido = mover_en(&doc, 3, "Hipótesis", true).unwrap();
        assert_eq!(
            textos(&leer_tareas(&subido))[2..4],
            ["Hipótesis", "Problema"]
        );
        assert_eq!(mover_en(&subido, 2, "Hipótesis", true).unwrap(), subido);
        // Quitar «Proyecto de tesis» se lleva lo suyo.
        let sin = quitar_en(&doc, 1, "Proyecto de tesis").unwrap();
        assert_eq!(
            sin,
            "# Universidad\n\n- [ ] Hacer mi tesis ➕ 2026-12-06\n- [ ] Pagar la matrícula"
        );
    }

    #[test]
    fn anivelar_deja_la_cabecera_al_nivel_pedido() {
        let t = leer_tareas(TESIS);
        assert_eq!(niveles(&anivelar(bloque(&t, 1), 0)), [0, 1, 1, 1]);
        assert_eq!(niveles(&anivelar(bloque(&t, 0), 2)), [2, 3, 3, 3, 3, 3]);
        assert!(anivelar(&[], 0).is_empty());
    }
}
