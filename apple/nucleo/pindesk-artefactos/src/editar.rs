//! **Editar a trozos exactos y leer con números de línea**, como un editor
//! de código (el `str_replace` de los agentes): todo o nada.

use crate::LETRAS_AL_LEER;

/// Un cambio: el texto exacto que hay y lo que va en su lugar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cambio {
    pub buscar: String,
    pub poner: String,
    /// Todas las veces que aparece (si no, tiene que aparecer una sola).
    pub todas: bool,
}

fn cortar(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// **Aplica los cambios en orden**; si uno no encaja, ninguno (y el motivo,
/// para el modelo). `Ok`: el texto nuevo y cuantas sustituciones se hicieron.
pub fn editar(texto: &str, cambios: &[Cambio]) -> Result<(String, usize), String> {
    let mut t = texto.to_string();
    let mut hechos = 0;
    for (i, c) in cambios.iter().enumerate() {
        let veces = t.matches(c.buscar.as_str()).count();
        if veces == 0 {
            let pista = parecida(&t, &c.buscar)
                .map(|(n, l)| format!(" Lo mas parecido (linea {n}): «{}»", cortar(&l, 160)))
                .unwrap_or_default();
            return Err(format!(
                "el cambio {}: «{}» no aparece en el archivo (tiene que ser exacto, con sus espacios).{pista} Usa leer_archivo para verlo.",
                i + 1,
                cortar(&c.buscar, 120)
            ));
        }
        if veces > 1 && !c.todas {
            return Err(format!(
                "el cambio {}: «{}» aparece {veces} veces; pon lineas de alrededor para que sea unico, o «todas»: true",
                i + 1,
                cortar(&c.buscar, 120)
            ));
        }
        t = if c.todas {
            t.replace(c.buscar.as_str(), &c.poner)
        } else {
            t.replacen(c.buscar.as_str(), &c.poner, 1)
        };
        hechos += if c.todas { veces } else { 1 };
    }
    Ok((t, hechos))
}

/// La línea del archivo más parecida a la primera línea de lo buscado (para
/// que el modelo vea su error): la que comparte más palabras.
fn parecida(t: &str, buscado: &str) -> Option<(usize, String)> {
    let primera = buscado.lines().find(|l| !l.trim().is_empty())?.trim();
    let mut palabras: Vec<&str> = primera
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|p| p.chars().count() > 2)
        .collect();
    palabras.sort_unstable();
    palabras.dedup();
    if palabras.is_empty() {
        return None;
    }
    let mut mejor: Option<(usize, &str, usize)> = None;
    for (i, l) in t.split('\n').enumerate() {
        let n = palabras.iter().filter(|p| l.contains(*p)).count();
        if n > 0 && mejor.is_none_or(|(_, _, m)| n > m) {
            mejor = Some((i + 1, l, n));
        }
    }
    mejor.map(|(i, l, _)| (i, l.trim().to_string()))
}

/// **Las líneas numeradas** `desde..=hasta`, hasta `letras` letras, y por
/// dónde seguir.
pub fn numerar(texto: &str, desde: usize, hasta: Option<usize>, letras: usize) -> String {
    let lineas: Vec<&str> = texto
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let total = lineas.len().max(1);
    let ini = desde.clamp(1, total);
    let fin = hasta.unwrap_or(total).clamp(ini, total);
    let ancho = fin.to_string().len();
    let mut s = String::new();
    let mut largo = 0;
    let mut ultima = ini - 1;
    for n in ini..=fin {
        let l = lineas.get(n - 1).copied().unwrap_or("");
        let l = if l.chars().count() > 400 {
            format!("{}…", cortar(l, 400))
        } else {
            l.to_string()
        };
        let fila = format!("{n:>ancho$}│ {l}\n");
        let su_largo = fila.chars().count();
        if largo + su_largo > letras && n > ini {
            break;
        }
        largo += su_largo;
        s.push_str(&fila);
        ultima = n;
    }
    if ultima < total {
        s.push_str(&format!(
            "(lineas {ini}–{ultima} de {total}: sigue con desde={})",
            ultima + 1
        ));
    } else {
        s.push_str(&format!("(lineas {ini}–{ultima} de {total})"));
    }
    s
}

/// [`numerar`] con el tope de siempre.
pub fn numerar_entero(texto: &str, desde: usize, hasta: Option<usize>) -> String {
    numerar(texto, desde, hasta, LETRAS_AL_LEER)
}
