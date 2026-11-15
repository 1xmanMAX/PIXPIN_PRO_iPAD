//! **Precios y horas de un texto, en codigo** (Android `Extraer`; la guia de
//! TypeSafe: lo que una expresion regular encuentra no se le pregunta a un
//! modelo). «89,99 €», «€89», «$1,299.00», «1.234 EUR»; «17:40».

/// Las monedas que van delante del numero, de la mas larga a la mas corta.
const DELANTE: [&str; 8] = ["US$", "R$", "EUR", "USD", "MXN", "€", "£", "$"];
/// Las que van detras.
const DETRAS: [&str; 8] = ["euros", "euro", "EUR", "USD", "MXN", "€", "£", "$"];

/// Lee un numero con forma de precio desde `i`: `\d{1,3}([.,\s]\d{3})*([.,]\d{1,2})?`.
/// Devuelve donde acaba.
fn numero_desde(c: &[char], i: usize) -> Option<usize> {
    let cifras = |desde: usize| c[desde..].iter().take_while(|x| x.is_ascii_digit()).count();
    let n = cifras(i);
    if n == 0 {
        return None;
    }
    // Un numero largo sin separadores tambien vale (1234 €).
    let mut j = i + n;
    if n <= 3 {
        // Grupos de miles.
        while matches!(c.get(j), Some('.' | ',' | ' '))
            && cifras(j + 1) == 3
            && !c.get(j + 4).is_some_and(char::is_ascii_digit)
        {
            j += 4;
        }
    }
    // Decimales.
    if matches!(c.get(j), Some('.' | ',')) {
        let d = cifras(j + 1);
        if (1..=2).contains(&d) && !c.get(j + 1 + d).is_some_and(char::is_ascii_digit) {
            j += 1 + d;
        }
    }
    Some(j)
}

fn empieza_con(c: &[char], i: usize, s: &str, sin_mayusculas: bool) -> bool {
    let s: Vec<char> = s.chars().collect();
    c.len() >= i + s.len()
        && c[i..i + s.len()].iter().zip(&s).all(|(a, b)| {
            if sin_mayusculas {
                a.to_lowercase().eq(b.to_lowercase())
            } else {
                a == b
            }
        })
}

/// **Los precios de un texto**, sin repetir y como mucho seis.
pub fn precios(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let mut v: Vec<String> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        // Moneda delante: «€89», «US$ 12», «EUR 1.234».
        let mut hecho = None;
        for m in DELANTE {
            if empieza_con(&c, i, m, true) {
                let ml = m.chars().count();
                let mut k = i + ml;
                if c.get(k) == Some(&' ') {
                    k += 1;
                }
                // Que la moneda no sea el final de una palabra («peseta$»).
                let suelta = i == 0 || !c[i - 1].is_alphanumeric();
                if suelta && let Some(fin) = numero_desde(&c, k) {
                    hecho = Some(fin);
                    break;
                }
            }
        }
        if hecho.is_none()
            && c[i].is_ascii_digit()
            && (i == 0 || !c[i - 1].is_alphanumeric())
            && let Some(fin) = numero_desde(&c, i)
        {
            let mut k = fin;
            if c.get(k) == Some(&' ') {
                k += 1;
            }
            for m in DETRAS {
                if empieza_con(&c, k, m, true) {
                    let e = k + m.chars().count();
                    let corta = !c.get(e).is_some_and(|x| x.is_alphanumeric());
                    if corta {
                        hecho = Some(e);
                        break;
                    }
                }
            }
        }
        match hecho {
            Some(fin) => {
                let s: String = c[i..fin].iter().collect();
                let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
                if !v.contains(&s) {
                    v.push(s);
                }
                i = fin;
            }
            None => i += 1,
        }
        if v.len() >= 6 {
            break;
        }
    }
    v
}

/// **Las horas de un texto** («17:40»), en «HH:MM», sin repetir y como
/// mucho ocho.
pub fn horas(t: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for m in pindesk_frase::calendario::horas_en(t) {
        let h = pindesk_frase::calendario::hhmm(m);
        if !v.contains(&h) {
            v.push(h);
        }
        if v.len() >= 8 {
            break;
        }
    }
    v
}

/// **Un precio como numero** (para ordenar en codigo): «1.234,56 €» →
/// 1234.56; `None` si no se entiende.
pub fn numero(precio: &str) -> Option<f64> {
    let d: String = precio
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    if d.is_empty() {
        return None;
    }
    let ultimo = d.rfind(['.', ',']);
    // Dos cifras tras el ultimo separador: decimales; si no, miles.
    let con_decimales = ultimo.is_some_and(|u| (1..=2).contains(&(d.len() - u - 1)));
    let (entero, dec) = match (con_decimales, ultimo) {
        (true, Some(u)) => (&d[..u], &d[u + 1..]),
        _ => (d.as_str(), ""),
    };
    let entero: String = entero.chars().filter(char::is_ascii_digit).collect();
    let entero = if entero.is_empty() {
        "0".to_string()
    } else {
        entero
    };
    let s = if dec.is_empty() {
        entero
    } else {
        format!("{entero}.{dec}")
    };
    s.parse().ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_precios_y_las_horas() {
        assert_eq!(
            precios("IB3166 Madrid 17:40 → Barcelona 18:55 89,90 €"),
            vec!["89,90 €"]
        );
        assert_eq!(precios("Desde €59 a las 7:10"), vec!["€59"]);
        assert_eq!(
            precios("Antes $1,299.00, ahora 1.234 EUR"),
            vec!["$1,299.00", "1.234 EUR"]
        );
        assert_eq!(horas("Desde €59 a las 7:10"), vec!["07:10"]);
        // Caso negativo: un numero sin moneda no es un precio.
        assert!(precios("Vuelo 3166, 2 escalas").is_empty());
    }

    #[test]
    fn los_precios_como_numero() {
        assert!((numero("1.234,56 €").unwrap() - 1234.56).abs() < 1e-9);
        assert!((numero("$1,299.00").unwrap() - 1299.0).abs() < 1e-9);
        assert!((numero("1.234 EUR").unwrap() - 1234.0).abs() < 1e-9);
        assert_eq!(numero("gratis"), None);
    }
}
