//! **`mas_acciones`: pocas herramientas por turno y las demas a peticion**
//! (17-nov-2026; el agente global ya lo hacia, `pindesk_agente::registro`).
//!
//! El chat «Asistente» mandaba a Claude y DeepSeek el catalogo entero (~140
//! herramientas): DeepSeek documenta un tope de 128 y a Claude un prompt tan
//! grande lo hace ir lento. Ahora cada turno lleva las que vienen a cuento
//! (`seleccion::para_la_nube`) y esta, que lista por su nombre las que se
//! quedaron fuera: si al modelo le hace falta alguna, la llama (con sus
//! nombres o sin nada) y en la vuelta siguiente las tiene. Nunca mas de
//! [`TOPE`] en una peticion.

use serde_json::{Value, json};

use crate::herramientas::Herramienta;

/// Su nombre.
pub const NOMBRE: &str = "mas_acciones";

/// **Lo maximo que se manda en una peticion**: el tope que documenta
/// DeepSeek (Claude aguanta mas, pero va mas lento con cada una).
pub const TOPE: usize = 128;

/// Lo que se deja libre para las que pone el propio turno
/// (`buscar_historial`, `memoria`, `ver_lienzo`, `pasos_del_pedido`,
/// `preguntar_usuario`), con aire: la seleccion se queda en
/// `TOPE - RESERVA`.
pub const RESERVA: usize = 8;

/// Las que pone el propio turno: no se quitan al recortar.
const DEL_TURNO: &[&str] = &[
    NOMBRE,
    crate::contexto::BUSCAR_HISTORIAL,
    crate::memoria::NOMBRE,
    crate::ojos::NOMBRE,
    crate::pasos::NOMBRE,
    crate::preguntar::NOMBRE,
];

/// **La herramienta**, con los nombres de las que quedaron `fuera`.
pub fn herramienta(fuera: &[&str]) -> Herramienta {
    Herramienta {
        nombre: NOMBRE.into(),
        descripcion: format!(
            "Para ir más rápido no te di todas las herramientas. Las que faltan: {}. \
             Si te hace falta alguna, llama a esta con sus nombres en «nombres» (o sin nada para traer todas las que quepan) \
             y en la vuelta siguiente las tendrás.",
            fuera.join(", ")
        ),
        parametros: json!({
            "type": "object",
            "properties": {
                "nombres": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "las herramientas que quieres (vacío: todas las que quepan)"
                }
            }
        }),
    }
}

/// Si `nombre` es de las que pone el propio turno (no se quitan al recortar).
pub fn es_del_turno(nombre: &str) -> bool {
    DEL_TURNO.contains(&nombre)
}

/// **`elegidas` con `mas_acciones` al final** si alguna de `todas` se quedo
/// fuera, sin pasar de `tope` (las ultimas elegidas ceden su sitio).
pub fn con_mas(
    mut elegidas: Vec<Herramienta>,
    todas: &[Herramienta],
    tope: usize,
) -> Vec<Herramienta> {
    elegidas.retain(|h| h.nombre != NOMBRE);
    let mut vistos = std::collections::HashSet::new();
    elegidas.retain(|h| vistos.insert(h.nombre.clone()));
    let cabe_todo = todas.iter().all(|t| vistos.contains(&t.nombre));
    if cabe_todo && elegidas.len() <= tope {
        return elegidas;
    }
    elegidas.truncate(tope.saturating_sub(1));
    let fuera: Vec<&str> = todas
        .iter()
        .map(|t| t.nombre.as_str())
        .filter(|n| !elegidas.iter().any(|e| e.nombre == *n))
        .collect();
    if !fuera.is_empty() {
        elegidas.push(herramienta(&fuera));
    }
    elegidas
}

/// Los nombres pedidos en los argumentos de una llamada a `mas_acciones`
/// (`{"nombres": [...]}`, o uno suelto en texto). Vacio: todas.
pub fn pedidas(argumentos: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(argumentos).unwrap_or(Value::Null);
    match v.get("nombres") {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        Some(Value::String(s)) => s
            .split([',', ' '])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    }
}

/// **Lo que se ofrece tras pedir mas**: lo de `actuales` (sin `mas_acciones`)
/// y, de `todas`, las `pedidas` (o, sin nombres, las que quepan en su orden),
/// sin pasar de [`TOPE`]; si aun queda alguna fuera, `mas_acciones` con las
/// que quedan. Devuelve la lista nueva y los nombres anadidos.
pub fn ampliar(
    actuales: &[Herramienta],
    todas: &[Herramienta],
    pedidas: &[String],
) -> (Vec<Herramienta>, Vec<String>) {
    let mut lista: Vec<Herramienta> = actuales
        .iter()
        .filter(|h| h.nombre != NOMBRE)
        .cloned()
        .collect();
    let candidatas: Vec<&Herramienta> = todas
        .iter()
        .filter(|t| !lista.iter().any(|h| h.nombre == t.nombre))
        .filter(|t| pedidas.is_empty() || pedidas.iter().any(|p| p == &t.nombre))
        .collect();
    let mut anadidas = Vec::new();
    for t in candidatas {
        // Hueco para `mas_acciones` si con esta aun quedaria alguna fuera.
        let quedarian = todas
            .iter()
            .filter(|x| x.nombre != t.nombre && !lista.iter().any(|h| h.nombre == x.nombre))
            .count();
        let hueco = if quedarian > 0 { TOPE - 1 } else { TOPE };
        if lista.len() >= hueco {
            break;
        }
        anadidas.push(t.nombre.clone());
        lista.push(t.clone());
    }
    let fuera: Vec<&str> = todas
        .iter()
        .map(|t| t.nombre.as_str())
        .filter(|n| !lista.iter().any(|h| h.nombre == *n))
        .collect();
    if !fuera.is_empty() {
        topar(&mut lista, TOPE - 1);
        lista.push(herramienta(&fuera));
    }
    (lista, anadidas)
}

/// **Nunca mas de `tope`**: se quitan las ultimas que no son del propio
/// turno (las del turno y `mas_acciones` se quedan).
pub fn topar(lista: &mut Vec<Herramienta>, tope: usize) {
    while lista.len() > tope {
        match lista.iter().rposition(|h| !es_del_turno(&h.nombre)) {
            Some(i) => {
                lista.remove(i);
            }
            None => {
                lista.truncate(tope);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn h(n: &str) -> Herramienta {
        Herramienta {
            nombre: n.into(),
            descripcion: String::new(),
            parametros: json!({"type": "object"}),
        }
    }

    fn muchas(n: usize) -> Vec<Herramienta> {
        (0..n).map(|i| h(&format!("h{i}"))).collect()
    }

    #[test]
    fn con_mas_solo_si_queda_alguna_fuera_y_sin_pasar_del_tope() {
        let todas = muchas(10);
        // Todas dentro: sin `mas_acciones`.
        let v = con_mas(todas.clone(), &todas, TOPE);
        assert_eq!(v.len(), 10);
        assert!(v.iter().all(|x| x.nombre != NOMBRE));
        // Tres dentro: `mas_acciones` con las otras siete.
        let v = con_mas(todas[..3].to_vec(), &todas, TOPE);
        assert_eq!(v.len(), 4);
        let mas = v.last().unwrap();
        assert_eq!(mas.nombre, NOMBRE);
        assert!(mas.descripcion.contains("h9") && !mas.descripcion.contains("h0,"));
        // Mas de las que caben: se recorta y se avisa.
        let todas = muchas(200);
        let v = con_mas(todas.clone(), &todas, TOPE);
        assert_eq!(v.len(), TOPE);
        assert_eq!(v.last().unwrap().nombre, NOMBRE);
    }

    #[test]
    fn ampliar_trae_las_pedidas_o_las_que_quepan() {
        let todas = muchas(200);
        let base = con_mas(todas[..5].to_vec(), &todas, TOPE - RESERVA);
        let (v, anadidas) = ampliar(&base, &todas, &["h150".into(), "no_existe".into()]);
        assert_eq!(anadidas, vec!["h150".to_string()]);
        assert!(v.iter().any(|x| x.nombre == "h150"));
        assert_eq!(v.last().unwrap().nombre, NOMBRE);
        // Sin nombres: hasta el tope, con `mas_acciones` por las que quedan.
        let (v, _) = ampliar(&base, &todas, &[]);
        assert_eq!(v.len(), TOPE);
        assert_eq!(v.last().unwrap().nombre, NOMBRE);
        // Si caben todas, ya no hace falta.
        let pocas = muchas(40);
        let (v, _) = ampliar(&pocas[..3], &pocas, &[]);
        assert_eq!(v.len(), 40);
        assert!(v.iter().all(|x| x.nombre != NOMBRE));
    }

    #[test]
    fn los_nombres_se_leen_en_lista_o_en_texto() {
        assert_eq!(pedidas(r#"{"nombres":["a","b"]}"#), vec!["a", "b"]);
        assert_eq!(pedidas(r#"{"nombres":"a, b"}"#), vec!["a", "b"]);
        assert!(pedidas("{}").is_empty());
        assert!(pedidas("roto").is_empty());
    }

    #[test]
    fn topar_respeta_las_del_turno() {
        let mut v = muchas(130);
        v.push(h(crate::preguntar::NOMBRE));
        topar(&mut v, TOPE);
        assert_eq!(v.len(), TOPE);
        assert_eq!(v.last().unwrap().nombre, crate::preguntar::NOMBRE);
    }
}
