//! **CSV y TSV** (`LectorCsv.kt`, §8.4): codificacion
//! ([`super::texto_de_archivo`]), separador (`,` `;` tabulador o `|`),
//! comillas dobles con `""` dentro, celdas con saltos de linea entre
//! comillas, finales de linea `\n`, `\r\n` o `\r`, filas de largo distinto
//! (se rellenan) y lineas vacias al final (se quitan). La primera fila es la
//! cabecera; la vista previa deja cambiarlo.

use std::collections::HashMap;

use super::detector_de_tipos;
use super::texto_de_archivo::{self, Codificacion};
use super::{TablaImportada, en_blanco};

/// Las extensiones que lee.
pub const EXTENSIONES: [&str; 4] = ["csv", "tsv", "tab", "txt"];

pub fn puede_importar(mime: &str, nombre: &str) -> bool {
    let ext = extension(nombre);
    EXTENSIONES.contains(&ext.as_str())
        || mime.starts_with("text/csv")
        || mime == "text/tab-separated-values"
        || mime == "application/csv"
        || mime == "text/comma-separated-values"
}

/// La extension en minusculas (`substringAfterLast('.', "")`).
pub fn extension(nombre: &str) -> String {
    nombre
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct Opciones {
    pub codificacion: Option<Codificacion>,
    pub separador: Option<char>,
    pub con_cabecera: bool,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones {
            codificacion: None,
            separador: None,
            con_cabecera: true,
        }
    }
}

/// Lo leido y lo que se adivino (la vista previa lo enseña y deja cambiarlo).
#[derive(Clone, Debug)]
pub struct Lectura {
    pub tabla: TablaImportada,
    pub codificacion: Codificacion,
    pub separador: char,
    pub crudas: Vec<Vec<String>>,
}

pub fn leer_bytes(bytes: &[u8], nombre: &str, op: &Opciones) -> Lectura {
    let leido = texto_de_archivo::leer(bytes, op.codificacion);
    let n = nombre.to_lowercase();
    let por_nombre = (n.ends_with(".tsv") || n.ends_with(".tab")).then_some('\t');
    let sep = op
        .separador
        .or(por_nombre)
        .unwrap_or_else(|| adivinar_separador(&leido.texto));
    let filas = partir(&leido.texto, sep, usize::MAX);
    Lectura {
        tabla: Tablas::de_filas(&filas, op.con_cabecera),
        codificacion: leido.codificacion,
        separador: sep,
        crudas: filas,
    }
}

pub fn leer_texto(texto: &str, op: &Opciones) -> Lectura {
    let sep = op.separador.unwrap_or_else(|| adivinar_separador(texto));
    let filas = partir(texto, sep, usize::MAX);
    Lectura {
        tabla: Tablas::de_filas(&filas, op.con_cabecera),
        codificacion: Codificacion::Utf8,
        separador: sep,
        crudas: filas,
    }
}

pub const SEPARADORES: [char; 4] = [',', ';', '\t', '|'];

/// El separador que da el mismo numero de columnas (> 1) en mas lineas de
/// las 30 primeras, contando solo fuera de comillas. Empate: el que da mas
/// columnas. Nada encaja: la coma.
pub fn adivinar_separador(texto: &str) -> char {
    let mut mejor = ',';
    let mut mejor_puntos = -1.0f64;
    for s in SEPARADORES {
        let filas: Vec<Vec<String>> = partir(texto, s, 30)
            .into_iter()
            .filter(|f| f.iter().any(|c| !c.is_empty()))
            .collect();
        if filas.is_empty() {
            continue;
        }
        let mut cuentas: HashMap<usize, usize> = HashMap::new();
        for f in &filas {
            *cuentas.entry(f.len()).or_insert(0) += 1;
        }
        let Some((&columnas, &veces)) = cuentas.iter().max_by_key(|(k, v)| (**v, **k)) else {
            continue;
        };
        if columnas < 2 {
            continue;
        }
        let puntos = veces as f64 / filas.len() as f64 * 1000.0 + columnas as f64;
        if puntos > mejor_puntos {
            mejor_puntos = puntos;
            mejor = s;
        }
    }
    mejor
}

/// RFC 4180 tolerante. `max`: deja de leer tras ese numero de filas.
pub fn partir(texto: &str, sep: char, max: usize) -> Vec<Vec<String>> {
    let mut filas: Vec<Vec<String>> = Vec::new();
    let mut fila: Vec<String> = Vec::new();
    let mut celda = String::new();
    let c: Vec<char> = texto.chars().collect();
    let n = c.len();
    let mut i = 0;
    let mut entre_comillas = false;
    let mut empezada = false;
    fn cerrar_celda(fila: &mut Vec<String>, celda: &mut String, empezada: &mut bool) {
        fila.push(std::mem::take(celda));
        *empezada = false;
    }
    while i < n && filas.len() < max {
        let ch = c[i];
        if entre_comillas {
            if ch == '"' {
                if i + 1 < n && c[i + 1] == '"' {
                    celda.push('"');
                    i += 2;
                    continue;
                }
                entre_comillas = false;
                i += 1;
                continue;
            }
            celda.push(ch);
            i += 1;
            continue;
        }
        if ch == '"' && celda.is_empty() && !empezada {
            entre_comillas = true;
            empezada = true;
            i += 1;
        } else if ch == sep {
            cerrar_celda(&mut fila, &mut celda, &mut empezada);
            i += 1;
        } else if ch == '\r' || ch == '\n' {
            cerrar_celda(&mut fila, &mut celda, &mut empezada);
            filas.push(std::mem::take(&mut fila));
            i += if ch == '\r' && i + 1 < n && c[i + 1] == '\n' {
                2
            } else {
                1
            };
        } else {
            celda.push(ch);
            i += 1;
        }
    }
    if filas.len() < max && (!celda.is_empty() || !fila.is_empty() || empezada) {
        cerrar_celda(&mut fila, &mut celda, &mut empezada);
        filas.push(fila);
    }
    // Las lineas vacias del final (una sola celda vacia) no son filas.
    while filas.last().is_some_and(|f| f.iter().all(String::is_empty)) {
        filas.pop();
    }
    filas
}

/// Ayudas comunes para montar una [`TablaImportada`].
pub struct Tablas;

impl Tablas {
    /// Filas crudas → tabla: cabecera (o «Columna N»), filas rellenas al
    /// mismo ancho y tipos sugeridos.
    pub fn de_filas(crudas: &[Vec<String>], con_cabecera: bool) -> TablaImportada {
        Self::de_filas_con(crudas, con_cabecera, ',', &|i| format!("Columna {}", i + 1))
    }

    /// Lo mismo con el decimal por defecto y el nombre de las columnas sin
    /// cabecera (la interfaz da «Columna N» traducido).
    pub fn de_filas_con(
        crudas: &[Vec<String>],
        con_cabecera: bool,
        decimal: char,
        nombre_columna: &dyn Fn(usize) -> String,
    ) -> TablaImportada {
        let ancho = crudas.iter().map(Vec::len).max().unwrap_or(0);
        let (cab, cuerpo): (&[String], &[Vec<String>]) = if con_cabecera && !crudas.is_empty() {
            (&crudas[0], &crudas[1..])
        } else {
            (&[], crudas)
        };
        let cabeceras = Self::cabeceras_limpias_con(
            &(0..ancho)
                .map(|i| cab.get(i).cloned().unwrap_or_default())
                .collect::<Vec<_>>(),
            nombre_columna,
        );
        let filas: Vec<Vec<String>> = cuerpo
            .iter()
            .filter(|f| f.iter().any(|c| !en_blanco(c)))
            .map(|f| {
                (0..ancho)
                    .map(|i| f.get(i).cloned().unwrap_or_default())
                    .collect()
            })
            .collect();
        let tipos = detector_de_tipos::sugerir(
            &cabeceras,
            &filas,
            decimal,
            super::lector_de_celdas::OrdenFecha::DiaMes,
        );
        TablaImportada {
            cabeceras,
            filas,
            tipos_sugeridos: tipos,
        }
    }

    /// Sin cabecera vacia ni repetida: «Columna 3», «Nombre (2)».
    pub fn cabeceras_limpias(c: &[String]) -> Vec<String> {
        Self::cabeceras_limpias_con(c, &|i| format!("Columna {}", i + 1))
    }

    pub fn cabeceras_limpias_con(
        c: &[String],
        nombre_columna: &dyn Fn(usize) -> String,
    ) -> Vec<String> {
        let mut vistos: HashMap<String, usize> = HashMap::new();
        c.iter()
            .enumerate()
            .map(|(i, s)| {
                let mut base = s.trim().replace('\n', " ");
                if base.is_empty() {
                    base = nombre_columna(i);
                }
                let n = vistos.entry(base.to_lowercase()).or_insert(0);
                *n += 1;
                if *n == 1 {
                    base
                } else {
                    format!("{base} ({n})")
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn v(f: &[&[&str]]) -> Vec<Vec<String>> {
        f.iter()
            .map(|r| r.iter().map(|s| s.to_string()).collect())
            .collect()
    }

    #[test]
    fn parte_con_comillas_y_saltos() {
        assert_eq!(
            partir("a,\"b,\"\"c\"\"\"\r\n\"x\ny\",z\n\n", ',', usize::MAX),
            v(&[&["a", "b,\"c\""], &["x\ny", "z"]])
        );
        assert_eq!(
            partir("a;b\rc;d", ';', usize::MAX),
            v(&[&["a", "b"], &["c", "d"]])
        );
    }

    #[test]
    fn adivina_el_separador() {
        assert_eq!(adivinar_separador("a;b;c\n1;2,5;3\n"), ';');
        assert_eq!(adivinar_separador("a\tb\n1\t2\n"), '\t');
        assert_eq!(adivinar_separador("solo"), ',');
        assert_eq!(adivinar_separador("a|b\n1|2"), '|');
    }

    #[test]
    fn cabeceras_sin_huecos_ni_repetidas() {
        let c = Tablas::cabeceras_limpias(&["".into(), "Nombre".into(), "nombre".into()]);
        assert_eq!(c, vec!["Columna 1", "Nombre", "nombre (2)"]);
    }
}
