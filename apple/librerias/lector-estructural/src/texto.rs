//! Lo común de leer texto: pasar los bytes a texto (UTF-8 o, si no lo es, Latin-1), partir en palabras
//! respetando las comillas, los pares `clave=valor` de las tablas de CSI y los números.

/// Los bytes como texto: UTF-8 si lo es; si no, Latin-1 (los archivos de Windows con acentos en ANSI).
pub fn a_texto(b: &[u8]) -> String {
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

/// Las palabras de un renglón, con lo de entre comillas dobles como una sola (sin las comillas).
pub fn palabras(linea: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut act = String::new();
    let mut dentro = false;
    let mut hubo = false;
    for c in linea.chars() {
        if c == '"' {
            dentro = !dentro;
            hubo = true;
            continue;
        }
        if c.is_whitespace() && !dentro {
            if !act.is_empty() || hubo {
                v.push(std::mem::take(&mut act));
            }
            hubo = false;
            continue;
        }
        act.push(c);
    }
    if !act.is_empty() || hubo {
        v.push(act);
    }
    v
}

/// Los pares `clave=valor` de un renglón de una tabla de CSI: la clave y el valor pueden ir entre comillas
/// (`"Unique Name"=1`, `Shape="I/Wide Flange"`); lo que no es un par se salta.
pub fn pares(linea: &str) -> Vec<(String, String)> {
    // Por bytes (las marcas, `"`, `=` y los espacios, son ASCII) y cortando trozos del renglón: sin pasarlo a una
    // lista de caracteres ni copiar carácter a carácter (las tablas grandes tienen millones de pares).
    let b = linea.as_bytes();
    let n = b.len();
    // El carácter en `i` es un espacio (también los de fuera de ASCII, como el de no separación).
    let espacio = |i: usize| -> (bool, usize) {
        let c = b[i];
        if c < 0x80 {
            (c.is_ascii_whitespace(), 1)
        } else {
            let ch = linea[i..].chars().next().unwrap_or(' ');
            (ch.is_whitespace(), ch.len_utf8())
        }
    };
    let saltar = |i: &mut usize| {
        while *i < n {
            let (e, l) = espacio(*i);
            if !e {
                break;
            }
            *i += l;
        }
    };
    let leer = |i: &mut usize, hasta_igual: bool| -> &str {
        saltar(i);
        if *i < n && b[*i] == b'"' {
            let desde = *i + 1;
            let hasta = b[desde..]
                .iter()
                .position(|&c| c == b'"')
                .map_or(n, |k| desde + k);
            *i = hasta + 1;
            &linea[desde..hasta]
        } else {
            let desde = *i;
            while *i < n {
                let (e, l) = espacio(*i);
                if e || (hasta_igual && b[*i] == b'=') {
                    break;
                }
                *i += l;
            }
            &linea[desde..*i]
        }
    };
    let mut v = Vec::with_capacity(12);
    let mut i = 0;
    while i < n {
        let k = leer(&mut i, true);
        if i < n && b[i] == b'=' {
            i += 1;
            let val = leer(&mut i, false);
            if !k.is_empty() {
                v.push((k.to_string(), val.to_string()));
            }
        } else if k.is_empty() && i < n {
            i += espacio(i).1;
        }
    }
    v
}

/// Un número (con `E` o `D` de exponente, con coma decimal si no hay punto); `None` si no lo es o no es finito.
pub fn numero(s: &str) -> Option<f64> {
    let t = s.trim().trim_end_matches([',', ';']);
    if t.is_empty() {
        return None;
    }
    let x = t.parse::<f64>().ok().or_else(|| {
        let u = t.replace(['D', 'd'], "E");
        u.parse::<f64>().ok().or_else(|| {
            if !t.contains('.') && t.matches(',').count() == 1 {
                t.replace(',', ".").parse().ok()
            } else {
                None
            }
        })
    })?;
    x.is_finite().then_some(x)
}

/// Si es «Yes» (o Sí, True, 1).
pub fn si(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "yes" | "y" | "true" | "1" | "si" | "sí"
    )
}

/// Un número con los decimales justos (sin ceros de más), para enseñarlo.
pub fn corto(x: f64) -> String {
    if !x.is_finite() {
        return "0".into();
    }
    let a = x.abs();
    let dec = if a >= 1000.0 {
        1
    } else if a >= 10.0 {
        3
    } else if a >= 0.01 || a == 0.0 {
        4
    } else {
        6
    };
    let s = format!("{x:.dec$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    if s == "-0" { "0".into() } else { s }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn palabras_con_comillas() {
        assert_eq!(
            palabras(
                r#"  FRAMESECTION  "W 14"  MATERIAL "A992Fy50"  SHAPE "I/Wide Flange"  D 500 "#
            ),
            vec![
                "FRAMESECTION",
                "W 14",
                "MATERIAL",
                "A992Fy50",
                "SHAPE",
                "I/Wide Flange",
                "D",
                "500"
            ]
        );
        assert_eq!(palabras(r#"a "" b"#), vec!["a", "", "b"]);
    }

    #[test]
    fn pares_de_csi() {
        let p = pares(
            r#"   "Unique Name"=1   UniquePt1=1  Shape="I/Wide Flange"   t3=12 Notes="Added 8/8/2018 4:55:42 PM""#,
        );
        assert_eq!(p[0], ("Unique Name".into(), "1".into()));
        assert_eq!(p[2], ("Shape".into(), "I/Wide Flange".into()));
        assert_eq!(p[3], ("t3".into(), "12".into()));
        assert_eq!(p[4].1, "Added 8/8/2018 4:55:42 PM");
        assert!(pares("basura sin igual").is_empty());
    }

    #[test]
    fn numeros() {
        assert_eq!(numero("1.5E-05"), Some(1.5e-5));
        assert_eq!(numero("2D3"), Some(2000.0));
        assert_eq!(numero("3,25"), Some(3.25));
        assert_eq!(numero("abc"), None);
        assert_eq!(numero("inf"), None);
        assert_eq!(corto(6000.0), "6000");
        assert_eq!(corto(0.25), "0.25");
        assert_eq!(corto(-0.0), "0");
    }
}
