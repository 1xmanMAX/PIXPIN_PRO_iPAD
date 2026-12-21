//! **Saca el JSON de lo que contesta el modelo, sin fiarse**
//! (`LectorDeRespuesta.kt`). Se prueba en este orden y se para en lo
//! primero que se lee:
//! 1. el texto tal cual (sin el bloque de codigo);
//! 2. desde la primera `{`/`[` hasta su cierre;
//! 3. con arreglos (comas colgando, comentarios, comillas tipograficas) y
//!    lectura laxa;
//! 4. si se corto, hasta el ultimo elemento completo, cerrando lo abierto.

use crate::conectores::json_ordenado::{self, Valor as V};

pub struct LectorDeRespuesta;

#[derive(Clone, Debug, PartialEq)]
pub struct Leido {
    pub filas: Vec<V>,
    pub reparada: bool,
    pub cortada: bool,
}

const CLAVES_DE_FILAS: [&str; 7] = [
    "filas",
    "rows",
    "items",
    "data",
    "datos",
    "resultados",
    "results",
];
const INTENTOS: usize = 64;

impl LectorDeRespuesta {
    /// El largo maximo que se lee de una respuesta.
    pub const LARGO_MAXIMO: usize = 2_000_000;

    /// Las filas de la respuesta, o nada si no hay forma de leer un JSON.
    pub fn leer(respuesta: &str) -> Option<Leido> {
        let t0: String = respuesta.chars().take(Self::LARGO_MAXIMO).collect();
        let t0 = t0
            .strip_prefix('\u{FEFF}')
            .unwrap_or(&t0)
            .trim()
            .to_string();
        if t0.is_empty() {
            return None;
        }
        let t = Self::sin_bloque_de_codigo(&t0);
        if let Some(f) = filas(&t) {
            return Some(Leido {
                filas: f,
                reparada: t != t0,
                cortada: false,
            });
        }
        let primera = t.find(['{', '['])?;
        let recorte = Self::recortar(&t);
        if let Some(r) = &recorte {
            if let Some(f) = filas(r) {
                return Some(Leido {
                    filas: f,
                    reparada: true,
                    cortada: false,
                });
            }
        }
        let arreglado = Self::arreglar(recorte.as_deref().unwrap_or(&t[primera..]));
        if let Some(f) = filas(&arreglado) {
            return Some(Leido {
                filas: f,
                reparada: true,
                cortada: false,
            });
        }
        let e = cerrar_cortado(&arreglado)?;
        filas_de(e).map(|f| Leido {
            filas: f,
            reparada: true,
            cortada: true,
        })
    }

    /// Quita ```json … ``` (se queda con lo de dentro del primer bloque).
    pub fn sin_bloque_de_codigo(t: &str) -> String {
        let Some(i) = t.find("```") else {
            return t.to_string();
        };
        let Some(fin_de_linea) = t[i..].find('\n').map(|n| n + i) else {
            return t.to_string();
        };
        match t[fin_de_linea..].find("```") {
            None => t[fin_de_linea + 1..].trim().to_string(),
            Some(j) => t[fin_de_linea + 1..fin_de_linea + j].trim().to_string(),
        }
    }

    /// Desde la primera `{` o `[` hasta su cierre (respetando las cadenas).
    pub fn recortar(t: &str) -> Option<String> {
        let inicio = t.find(['{', '['])?;
        let mut pila = 0usize;
        let mut en_cadena = false;
        let mut escape = false;
        for (i, c) in t[inicio..].char_indices() {
            if en_cadena {
                if escape {
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == '"' {
                    en_cadena = false;
                }
                continue;
            }
            match c {
                '"' => en_cadena = true,
                '{' | '[' => pila += 1,
                '}' | ']' => {
                    if pila == 0 {
                        return None;
                    }
                    pila -= 1;
                    if pila == 0 {
                        return Some(t[inicio..inicio + i + c.len_utf8()].to_string());
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Comillas tipograficas fuera de las cadenas, comentarios `//` y
    /// `/* */`, y comas colgando antes de `}` o `]`.
    pub fn arreglar(t: &str) -> String {
        let c: Vec<char> = t.chars().collect();
        let mut s: Vec<char> = Vec::with_capacity(c.len());
        let mut en_cadena = false;
        let mut escape = false;
        let mut i = 0;
        while i < c.len() {
            let ch = c[i];
            if en_cadena {
                s.push(ch);
                if escape {
                    escape = false;
                } else if ch == '\\' {
                    escape = true;
                } else if ch == '"' || ch == '”' {
                    if ch == '”' {
                        let n = s.len();
                        s[n - 1] = '"';
                    }
                    en_cadena = false;
                }
                i += 1;
                continue;
            }
            if ch == '"' || ch == '“' || ch == '”' {
                s.push('"');
                en_cadena = true;
            } else if ch == '/' && c.get(i + 1) == Some(&'/') {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            } else if ch == '/' && c.get(i + 1) == Some(&'*') {
                let mut j = i + 2;
                while j + 1 < c.len() && !(c[j] == '*' && c[j + 1] == '/') {
                    j += 1;
                }
                i = if j + 1 < c.len() { j + 2 } else { c.len() };
                continue;
            } else if ch == '}' || ch == ']' {
                let mut k = s.len();
                while k > 0 && s[k - 1].is_whitespace() {
                    k -= 1;
                }
                if k > 0 && s[k - 1] == ',' {
                    s.remove(k - 1);
                }
                s.push(ch);
            } else {
                s.push(ch);
            }
            i += 1;
        }
        s.into_iter().collect()
    }
}

/// Solo vale un objeto o una lista.
fn parsear(s: &str) -> Option<V> {
    if s.trim().is_empty() {
        return None;
    }
    json_ordenado::leer(s.trim())
        .or_else(|| json_ordenado::leer_laxo(s.trim()))
        .filter(|e| matches!(e, V::Objeto(_) | V::Lista(_)))
}

fn filas(s: &str) -> Option<Vec<V>> {
    parsear(s).and_then(filas_de)
}

/// `{"filas":[…]}` (o `rows`…), una lista de filas, o un objeto suelto que
/// es una fila.
fn filas_de(e: V) -> Option<Vec<V>> {
    match e {
        V::Lista(l) => Some(l),
        V::Objeto(campos) => {
            let clave = CLAVES_DE_FILAS.iter().find(|k| {
                campos
                    .iter()
                    .any(|(c, v)| c.eq_ignore_ascii_case(k) && matches!(v, V::Lista(_)))
            });
            match clave {
                Some(k) => campos
                    .into_iter()
                    .find(|(c, v)| c.eq_ignore_ascii_case(k) && matches!(v, V::Lista(_)))
                    .and_then(|(_, v)| match v {
                        V::Lista(l) => Some(l),
                        _ => None,
                    }),
                None if campos.is_empty() => Some(Vec::new()),
                None => Some(vec![V::Objeto(campos)]),
            }
        }
        _ => None,
    }
}

/// **Una respuesta cortada**: se prueba a cortar justo detras de cada `}` o
/// `]`, desde el final, cerrando lo que quedaba abierto.
fn cerrar_cortado(t: &str) -> Option<V> {
    let inicio = t.find(['{', '['])?;
    let mut cortes: Vec<(usize, String)> = Vec::new();
    let mut pila = String::new();
    let mut en_cadena = false;
    let mut escape = false;
    for (i, c) in t[inicio..].char_indices() {
        if en_cadena {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                en_cadena = false;
            }
            continue;
        }
        match c {
            '"' => en_cadena = true,
            '{' | '[' => pila.push(c),
            '}' | ']' => {
                if pila.pop().is_none() {
                    break;
                }
                if !pila.is_empty() {
                    cortes.push((inicio + i + c.len_utf8(), pila.clone()));
                }
            }
            _ => {}
        }
    }
    for (fin, abiertos) in cortes.iter().rev().take(INTENTOS) {
        let cierre: String = abiertos
            .chars()
            .rev()
            .map(|c| if c == '{' { '}' } else { ']' })
            .collect();
        let intento = format!("{}{}", &t[inicio..*fin], cierre);
        if let Some(e) = parsear(&LectorDeRespuesta::arreglar(&intento)) {
            return Some(e);
        }
    }
    None
}
