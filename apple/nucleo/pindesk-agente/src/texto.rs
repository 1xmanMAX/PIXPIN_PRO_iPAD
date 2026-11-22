//! **El texto llano** con el que se comparan nombres y ordenes: minusculas,
//! sin tildes ni signos, y la distancia entre dos palabras para perdonar una
//! letra de mas o de menos («presupusto», «Lma»).

/// Una letra sin su tilde (y la ñ como n: «Ñandú» y «nandu» son el mismo
/// chat dicho a la carrera).
fn sin_tilde(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        otra => otra,
    }
}

/// **Las letras sin sus marcas**, de cualquier idioma (16-nov-2026, Android
/// f0792302: «Demonstração» no casaba porque la ç y la ã se quedaban, y un
/// nombre guardado en NFD —letra y marca aparte— se partia en dos palabras):
/// se descompone (NFD) y se quitan las marcas, venga como venga escrito. Las
/// silabas del coreano se dejan enteras (descompuestas serian otras letras).
pub(crate) fn sin_marcas(t: &str) -> impl Iterator<Item = char> + '_ {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::is_combining_mark;
    t.chars()
        .flat_map(|c| {
            let hangul = ('\u{AC00}'..='\u{D7A3}').contains(&c);
            let v: Vec<char> = if hangul {
                vec![c]
            } else {
                std::iter::once(c).nfd().collect()
            };
            v
        })
        .filter(|c| !is_combining_mark(*c))
}

/// **Minusculas, sin tildes y sin signos**: lo que no es letra ni numero es
/// un espacio, y los espacios seguidos uno.
pub fn llano(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut espacio = true;
    for c in sin_marcas(t).flat_map(char::to_lowercase).map(sin_tilde) {
        if c.is_alphanumeric() {
            s.push(c);
            espacio = false;
        } else if !espacio {
            s.push(' ');
            espacio = true;
        }
    }
    s.trim_end().to_string()
}

/// Las palabras llanas de `t`.
pub fn palabras(t: &str) -> Vec<String> {
    llano(t)
        .split(' ')
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect()
}

/// `nombre` sin su extension («Presupuesto obra.pdf» → «Presupuesto obra»).
/// Solo una extension corta de letras y numeros: «v2.1 final» se queda.
pub fn sin_extension(nombre: &str) -> &str {
    match nombre.rfind('.') {
        Some(i)
            if i > 0
                && (1..=5).contains(&(nombre.len() - i - 1))
                && nombre[i + 1..].chars().all(|c| c.is_ascii_alphanumeric())
                && nombre[i + 1..].chars().any(|c| c.is_ascii_alphabetic()) =>
        {
            &nombre[..i]
        }
        _ => nombre,
    }
}

/// La extension en minusculas (`pdf`), o vacia.
pub fn extension(nombre: &str) -> String {
    let base = sin_extension(nombre);
    if base.len() == nombre.len() {
        String::new()
    } else {
        nombre[base.len() + 1..].to_ascii_lowercase()
    }
}

/// **Distancia de edicion** con trasposiciones (Damerau, la «optima»): cuantas
/// letras hay que cambiar, poner, quitar o cruzar para pasar de una a otra.
pub fn distancia(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    if n == 0 || m == 0 {
        return n.max(m);
    }
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, fila) in d.iter_mut().enumerate() {
        fila[0] = i;
    }
    for (j, celda) in d[0].iter_mut().enumerate() {
        *celda = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let coste = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + coste);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[n][m]
}

/// **Cuanto se parecen dos palabras llanas** (0 a 1): iguales 1; una empieza
/// por la otra (4 letras o mas) 0,85; una errata (una letra en 4-6, dos desde
/// 7) 0,75; si no, nada. Los numeros, solo iguales.
pub fn parecido(q: &str, n: &str) -> f64 {
    if q == n {
        return 1.0;
    }
    if q.chars().all(|c| c.is_ascii_digit()) || n.chars().all(|c| c.is_ascii_digit()) {
        return 0.0;
    }
    let (lq, ln) = (q.chars().count(), n.chars().count());
    if lq.min(ln) >= 4 && (n.starts_with(q) || q.starts_with(n)) {
        return 0.85;
    }
    let corto = lq.min(ln);
    let tope = match corto {
        0..=3 => 0,
        4..=6 => 1,
        _ => 2,
    };
    if tope > 0 && lq.abs_diff(ln) <= tope && distancia(q, n) <= tope {
        return 0.75;
    }
    0.0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// **En portugues y en NFD** (Android f0792302): la ç y la ã fuera, y
    /// la letra con su marca aparte no se parte en dos palabras.
    #[test]
    fn llano_quita_las_marcas_de_cualquier_idioma_tambien_en_nfd() {
        let nfc = "Técnicas de Demonstração";
        let nfd = "Te\u{301}cnicas de Demonstrac\u{327}a\u{303}o";
        assert_eq!(llano(nfc), "tecnicas de demonstracao");
        assert_eq!(llano(nfd), llano(nfc));
        assert_eq!(llano("Şişli Göğüs Łódź"), "sisli gogus łodz");
        // Negativo: el coreano no se deshace en otras letras.
        assert_eq!(llano("한국어 문서"), "한국어 문서");
    }

    #[test]
    fn llano_quita_tildes_signos_y_mayusculas() {
        assert_eq!(
            llano("  ¡Ábreme el «Presupuesto_Obra»!  "),
            "abreme el presupuesto obra"
        );
        assert_eq!(llano("Ñandú, Lima"), "nandu lima");
        assert_eq!(
            palabras("Plano 1er-piso.dwg"),
            ["plano", "1er", "piso", "dwg"]
        );
    }

    #[test]
    fn la_extension_se_aparta() {
        assert_eq!(sin_extension("Presupuesto obra.pdf"), "Presupuesto obra");
        assert_eq!(extension("Presupuesto obra.PDF"), "pdf");
        assert_eq!(sin_extension("informe v2.1"), "informe v2.1");
        assert_eq!(extension("sin punto"), "");
    }

    #[test]
    fn las_erratas_se_perdonan_y_lo_distinto_no() {
        assert_eq!(distancia("presupuesto", "presupusto"), 1);
        assert_eq!(distancia("lmia", "lima"), 1);
        assert!(parecido("presupusto", "presupuesto") >= 0.75);
        assert!(parecido("presu", "presupuesto") >= 0.85);
        assert_eq!(parecido("casa", "cosa2"), 0.0);
        assert_eq!(parecido("2025", "2026"), 0.0);
        assert_eq!(parecido("sol", "sal"), 0.0);
    }
}
