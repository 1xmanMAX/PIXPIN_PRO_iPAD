//! Lo pequeño de texto que comparten las reglas: minusculas sin tildes,
//! palabras y recortes por letras (nunca por bytes).

/// Minusculas y sin tildes (la de las fechas del agente).
pub fn plano(t: &str) -> String {
    pindesk_frase::fechas::normalizar(t)
}

/// Las palabras de un texto ya [`plano`]: letras y cifras seguidas.
pub fn palabras(t: &str) -> Vec<&str> {
    t.split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect()
}

/// **Si `t` (plano) lleva alguna de las frases de `patrones`**, con limites
/// de palabra. Cada patron son palabras separadas por espacios; una palabra
/// que acaba en `*` vale como prefijo («suscrib*»).
pub fn hay(t: &str, patrones: &[&str]) -> bool {
    let ps = palabras(t);
    patrones.iter().any(|pat| {
        let partes: Vec<&str> = pat.split(' ').filter(|x| !x.is_empty()).collect();
        if partes.is_empty() || ps.len() < partes.len() {
            return false;
        }
        (0..=ps.len() - partes.len()).any(|i| {
            partes
                .iter()
                .enumerate()
                .all(|(k, x)| match x.strip_suffix('*') {
                    Some(pre) => ps[i + k].starts_with(pre),
                    None => ps[i + k] == *x,
                })
        })
    })
}

/// Los primeros `n` caracteres.
pub fn cortar(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `s` acotado a `n` caracteres, con «…» si se corto.
pub fn con_puntos(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        let mut r: String = s.chars().take(n.saturating_sub(1)).collect();
        r.push('…');
        r
    } else {
        s.to_string()
    }
}

/// Cuantos caracteres.
pub fn largo(s: &str) -> usize {
    s.chars().count()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn frases_con_limites_y_prefijos() {
        assert!(hay(&plano("Suscríbete ya"), &["suscrib*"]));
        assert!(hay(
            "realizar el pedido",
            &["realizar el pedido", "realizar pedido"]
        ));
        assert!(!hay("compras", &["compra"]));
        assert_eq!(con_puntos("abcdef", 4), "abc…");
        assert_eq!(cortar("añadir", 2), "añ");
    }
}
