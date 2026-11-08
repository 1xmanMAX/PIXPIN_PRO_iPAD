//! **La revisión que va con cada archivo creado o cambiado**: lo que un buen
//! revisor miraría primero. No ejecuta nada: mira la forma (cortado, sin
//! cerrar, sin lo que necesita un teléfono). El modelo la lee en el
//! resultado de la herramienta y se corrige con `editar_archivo`.

use crate::extension;

/// Las veces que `aguja` aparece en `t` seguida de algo que no es letra,
/// número ni `_` (el `\b` del final de una expresión regular).
fn cuenta_palabra(t: &str, aguja: &str) -> usize {
    t.match_indices(aguja)
        .filter(|(i, _)| {
            t[i + aguja.len()..]
                .chars()
                .next()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
        })
        .count()
}

fn es_de_palabra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `(src|href)\s*=\s*["']http://`
fn carga_por_http(bajo: &str) -> bool {
    for atributo in ["src", "href"] {
        for (i, _) in bajo.match_indices(atributo) {
            let resto = bajo[i + atributo.len()..].trim_start();
            let Some(resto) = resto.strip_prefix('=') else {
                continue;
            };
            let resto = resto.trim_start();
            let Some(resto) = resto.strip_prefix(['"', '\'']) else {
                continue;
            };
            if resto.starts_with("http://") {
                return true;
            }
        }
    }
    false
}

/// `\balert\s*\(`
fn llama_a_alert(bajo: &str) -> bool {
    bajo.match_indices("alert").any(|(i, _)| {
        let antes_bien = bajo[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !es_de_palabra(c));
        antes_bien && bajo[i + 5..].trim_start().starts_with('(')
    })
}

/// **La revisión**: vacía si está bien.
pub fn revisar(nombre: &str, t: &str) -> Vec<String> {
    let ext = extension(nombre);
    let mut r = Vec::new();
    match ext.as_str() {
        "html" | "htm" => {
            // ASCII: las posiciones no se mueven (las etiquetas son ASCII).
            let bajo = t.to_ascii_lowercase();
            if !bajo.contains("</html>") && bajo.contains("<html") {
                r.push("no termina en </html>: parece cortado; completalo con editar_archivo (o crealo mas compacto)".into());
            }
            let abren = cuenta_palabra(&bajo, "<script");
            let cierran = bajo.matches("</script>").count();
            if abren != cierran {
                r.push(format!("hay {abren} <script> y {cierran} </script>"));
            }
            let s_abre = cuenta_palabra(&bajo, "<style");
            let s_cierra = bajo.matches("</style>").count();
            if s_abre != s_cierra {
                r.push(format!("hay {s_abre} <style> y {s_cierra} </style>"));
            }
            if !bajo.contains("name=\"viewport\"")
                && !bajo.contains("name='viewport'")
                && !bajo.contains("name=viewport")
            {
                r.push("le falta <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">: en el telefono o en una ventana estrecha se vera diminuto".into());
            }
            if !bajo.contains("charset") {
                r.push("le falta <meta charset=\"utf-8\"> (las tildes pueden salir mal)".into());
            }
            if carga_por_http(&bajo) {
                r.push(
                    "carga algo por http:// (sin s): no cargara; usa https:// o mételo dentro"
                        .into(),
                );
            }
            if bajo.contains("localstorage") && !bajo.contains("try") {
                r.push("usa localStorage sin try/catch: si falla, la app se rompe".into());
            }
            if llama_a_alert(&bajo) {
                r.push(
                    "usa alert(): en el visor queda feo; muestra el mensaje dentro de la pagina"
                        .into(),
                );
            }
            r.extend(llaves_desparejadas(&guiones(t)));
        }
        "svg" => {
            if !t.contains("<svg") {
                r.push("no hay <svg>".into());
            }
            if !t.contains("</svg>") {
                r.push("no termina en </svg>: parece cortado".into());
            }
            if !t.contains("xmlns") {
                r.push("le falta xmlns=\"http://www.w3.org/2000/svg\"".into());
            }
        }
        "json" => {
            if let Err(e) = serde_json::from_str::<serde_json::Value>(t) {
                let m: String = e.to_string().chars().take(120).collect();
                r.push(format!("no es JSON valido: {m}"));
            }
        }
        "csv" | "tsv" => {
            let cabeza = t.split('\n').next().unwrap_or("");
            let sep = if ext == "tsv" {
                '\t'
            } else if cabeza.matches(';').count() > cabeza.matches(',').count() {
                ';'
            } else {
                ','
            };
            let cols: Vec<usize> = t
                .split('\n')
                .filter(|l| !l.trim().is_empty())
                .map(|l| columnas(l, sep))
                .collect();
            if let Some(&primera) = cols.first()
                && let Some((i, n)) = cols.iter().enumerate().find(|(_, n)| **n != primera)
            {
                r.push(format!(
                    "la fila {} tiene {n} columnas y la primera {primera}",
                    i + 1
                ));
            }
        }
        "js" => r.extend(llaves_desparejadas(t)),
        _ => {}
    }
    r
}

/// La revisión en una línea o dos, para el resultado de la herramienta.
pub fn con_revision(nombre: &str, texto: &str) -> String {
    let r = revisar(nombre, texto);
    if r.is_empty() {
        "Revision: bien (cerrado y con lo necesario).".into()
    } else {
        let mut s = String::from("Revision, arreglalo con editar_archivo:");
        for x in r {
            s.push_str("\n- ");
            s.push_str(&x);
        }
        s
    }
}

fn columnas(l: &str, sep: char) -> usize {
    let mut n = 1;
    let mut comillas = false;
    for c in l.chars() {
        if c == '"' {
            comillas = !comillas;
        } else if c == sep && !comillas {
            n += 1;
        }
    }
    n
}

/// El JS de dentro de los `<script>` sin `src`.
fn guiones(html: &str) -> String {
    let bajo = html.to_ascii_lowercase();
    let mut partes = Vec::new();
    let mut desde = 0;
    while let Some(i) = bajo[desde..].find("<script") {
        let ini = desde + i;
        let Some(gt) = bajo[ini..].find('>').map(|g| ini + g) else {
            break;
        };
        let atributos = &bajo[ini + 7..gt];
        let con_src = atributos.match_indices("src=").any(|(j, _)| {
            atributos[..j]
                .chars()
                .next_back()
                .is_none_or(|c| !es_de_palabra(c))
        });
        let Some(fin) = bajo[gt + 1..].find("</script>").map(|f| gt + 1 + f) else {
            break;
        };
        if !con_src {
            partes.push(&html[gt + 1..fin]);
        }
        desde = fin + 9;
    }
    partes.join("\n")
}

/// **Llaves, corchetes y paréntesis sin pareja** en un JS, saltando textos,
/// plantillas y comentarios. Las expresiones regulares, a medias: si hay
/// `/…/` raras puede fallar, por eso solo avisa. Es lo que deja un archivo
/// cortado.
pub fn llaves_desparejadas(js: &str) -> Vec<String> {
    if js.trim().is_empty() {
        return Vec::new();
    }
    let c: Vec<char> = js.chars().collect();
    let n = c.len();
    let mut pila: Vec<char> = Vec::new();
    let mut i = 0;
    let mut dudoso = false;
    let pareja = |x: char| match x {
        ')' => '(',
        ']' => '[',
        _ => '{',
    };
    while i < n {
        let x = c[i];
        if x == '/' && i + 1 < n && c[i + 1] == '/' {
            while i < n && c[i] != '\n' {
                i += 1;
            }
        } else if x == '/' && i + 1 < n && c[i + 1] == '*' {
            let mut f = i + 2;
            while f + 1 < n && !(c[f] == '*' && c[f + 1] == '/') {
                f += 1;
            }
            i = if f + 1 < n { f + 1 } else { n };
        } else if x == '"' || x == '\'' || x == '`' {
            i += 1;
            while i < n && c[i] != x {
                if c[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
        } else if x == '/' {
            // ¿Una expresión regular? Si lo anterior no es algo que dé un
            // valor, sí.
            let antes = c[..i].iter().rev().find(|c| !c.is_whitespace()).copied();
            if antes.is_none_or(|a| "(,=:[!&|?{};+-*%<>~^".contains(a)) {
                i += 1;
                let mut en_clase = false;
                while i < n && c[i] != '\n' {
                    let d = c[i];
                    if d == '\\' {
                        i += 1;
                    } else if d == '[' {
                        en_clase = true;
                    } else if d == ']' {
                        en_clase = false;
                    } else if d == '/' && !en_clase {
                        break;
                    }
                    i += 1;
                }
                if i >= n || c[i] == '\n' {
                    dudoso = true;
                }
            }
        } else if "([{".contains(x) {
            pila.push(x);
        } else if ")]}".contains(x) {
            if pila.last() != Some(&pareja(x)) {
                if dudoso {
                    return Vec::new();
                }
                let cerca: String = c[i.saturating_sub(40)..=i]
                    .iter()
                    .collect::<String>()
                    .replace('\n', " ");
                return vec![format!(
                    "en el JavaScript sobra o no encaja un «{x}» (cerca de: «{}»)",
                    cerca.trim()
                )];
            }
            pila.pop();
        }
        i += 1;
    }
    if !pila.is_empty() && !dudoso {
        return vec![format!(
            "en el JavaScript quedan {} «{}» sin cerrar: parece cortado o le falta un cierre",
            pila.len(),
            pila.iter().collect::<String>()
        )];
    }
    Vec::new()
}
