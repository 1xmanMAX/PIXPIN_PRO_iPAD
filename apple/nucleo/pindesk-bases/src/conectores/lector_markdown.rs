//! **Tablas GFM de Markdown** (`LectorMarkdown.kt`, §8.4), pegadas o desde
//! un `.md`: la primera tabla del texto (cabecera, linea de alineacion
//! `---`, `:--:`, y filas), con o sin barras en los extremos, `\|` como
//! barra literal y `<br>` como salto de linea dentro de la celda. Lo de
//! fuera de la tabla se ignora.

use super::TablaImportada;
use super::lector_csv::{Tablas, extension};

pub fn puede_importar(mime: &str, nombre: &str) -> bool {
    matches!(extension(nombre).as_str(), "md" | "markdown") || mime == "text/markdown"
}

/// `^\s*\|?\s*:?-{1,}:?\s*(\|\s*:?-{1,}:?\s*)*\|?\s*$`
fn es_alineacion(l: &str) -> bool {
    let c: Vec<char> = l.chars().collect();
    let mut i = 0;
    let esp = |i: &mut usize| {
        while *i < c.len() && super::es_espacio_java(c[*i]) {
            *i += 1;
        }
    };
    // Un trozo `\s*:?-+:?\s*`.
    let trozo = |i: &mut usize| -> bool {
        esp(i);
        if *i < c.len() && c[*i] == ':' {
            *i += 1;
        }
        let ini = *i;
        while *i < c.len() && c[*i] == '-' {
            *i += 1;
        }
        if *i == ini {
            return false;
        }
        if *i < c.len() && c[*i] == ':' {
            *i += 1;
        }
        esp(i);
        true
    };
    esp(&mut i);
    if i < c.len() && c[i] == '|' {
        i += 1;
    }
    if !trozo(&mut i) {
        return false;
    }
    loop {
        if i < c.len() && c[i] == '|' {
            let mut j = i + 1;
            if trozo(&mut j) {
                i = j;
                continue;
            }
            // Barra final.
            i += 1;
            esp(&mut i);
            return i == c.len();
        }
        return i == c.len();
    }
}

/// Todas las tablas del texto, en orden.
pub fn tablas(texto: &str) -> Vec<Vec<Vec<String>>> {
    let normal = texto.replace("\r\n", "\n").replace('\r', "\n");
    let lineas: Vec<&str> = normal.split('\n').collect();
    let mut r = Vec::new();
    let mut i = 0;
    while i + 1 < lineas.len() {
        let cab = lineas[i];
        if cab.contains('|') && es_alineacion(lineas[i + 1]) {
            let mut filas = vec![celdas(cab)];
            let mut j = i + 2;
            while j < lineas.len() && lineas[j].contains('|') && !super::en_blanco(lineas[j]) {
                filas.push(celdas(lineas[j]));
                j += 1;
            }
            r.push(filas);
            i = j;
            continue;
        }
        i += 1;
    }
    r
}

pub fn leer_texto(texto: &str, con_cabecera: bool) -> Option<TablaImportada> {
    tablas(texto)
        .into_iter()
        .next()
        .map(|t| Tablas::de_filas(&t, con_cabecera))
}

pub fn celdas(linea: &str) -> Vec<String> {
    let mut t = linea.trim();
    if let Some(r) = t.strip_prefix('|') {
        t = r;
    }
    if t.ends_with('|') && !t.ends_with("\\|") {
        t = &t[..t.len() - 1];
    }
    let c: Vec<char> = t.chars().collect();
    let mut r = Vec::new();
    let mut sb = String::new();
    let mut codigo = false;
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch == '\\' && i + 1 < c.len() && c[i + 1] == '|' {
            sb.push('|');
            i += 2;
            continue;
        }
        if ch == '`' {
            codigo = !codigo;
            sb.push(ch);
        } else if ch == '|' && !codigo {
            r.push(limpiar(&sb));
            sb.clear();
        } else {
            sb.push(ch);
        }
        i += 1;
    }
    r.push(limpiar(&sb));
    r
}

/// Recorta y cambia `<br>`, `<br/>` y `<br />` (sin mayusculas) por saltos.
fn limpiar(s: &str) -> String {
    let t = s.trim();
    let mut out = String::with_capacity(t.len());
    let mut resto = t;
    while let Some(i) = resto.to_ascii_lowercase().find("<br") {
        out.push_str(&resto[..i]);
        let tras = &resto[i + 3..];
        let sin_esp = tras.trim_start_matches(super::es_espacio_java);
        let sin_barra = sin_esp.strip_prefix('/').unwrap_or(sin_esp);
        if let Some(r) = sin_barra.strip_prefix('>') {
            out.push('\n');
            resto = r;
        } else {
            out.push_str(&resto[i..i + 3]);
            resto = tras;
        }
    }
    out.push_str(resto);
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_la_primera_tabla() {
        let t = tablas("x\n| a | b |\n|:--|--:|\n| 1 \\| 2 | uno<br>dos |\n\nfin");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0][1], vec!["1 | 2".to_string(), "uno\ndos".to_string()]);
        assert!(es_alineacion("---|---"));
        assert!(es_alineacion("| :---: | --- |"));
        assert!(!es_alineacion("| a | b |"));
    }
}
