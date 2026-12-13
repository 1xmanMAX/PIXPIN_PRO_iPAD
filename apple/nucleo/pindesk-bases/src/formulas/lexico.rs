//! **Analizador lexico** (§7.1; `Lexico.kt`). Parte la fuente en piezas con
//! su posicion. Las posiciones son **unidades UTF-16**, como en Android
//! (0 = primer caracter, `hasta` excluido), para que los errores digan lo
//! mismo en los dos sitios.
//!
//! Las palabras se comparan sin mayusculas ni tildes ([`normalizar`]). Con
//! coma decimal (es, fr, de…), «1,5» es un numero y la coma no separa datos
//! (se separan con «;», que vale siempre).

use super::numeros::{self, Big};
use super::textos::{TextosDeFormulas, claves};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TipoPieza {
    Numero,
    Texto,
    Nombre,
    Palabra,
    Operador,
    Abre,
    Cierra,
    Separador,
    Fin,
}

#[derive(Clone, Debug)]
pub(crate) struct Pieza {
    pub tipo: TipoPieza,
    pub desde: i32,
    pub hasta: i32,
    /// Lo escrito tal cual (para los mensajes).
    pub crudo: String,
    /// PALABRA: normalizada; NOMBRE y TEXTO: el contenido; OPERADOR: el canonico.
    pub valor: String,
    pub numero: Option<Big>,
}

/// Error de compilacion con su posicion.
#[derive(Clone, Debug)]
pub(crate) struct FalloDeCompilacion {
    pub codigo: &'static str,
    pub mensaje: String,
    pub desde: i32,
    pub hasta: i32,
}

/// Minusculas y sin tildes (ñ → n), caracter a caracter (`Char.lowercaseChar`).
pub(crate) fn normalizar(s: &str) -> String {
    s.chars().map(normalizar_char).collect()
}

pub(crate) fn normalizar_char(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
        'ñ' | 'Ñ' => 'n',
        otro => otro.to_lowercase().next().unwrap_or(otro),
    }
}

/// Primeras cifras («cero») de los bloques de cifras decimales (Nd) del
/// plano basico, como `Char.isDigit` de Kotlin.
const CEROS: [u16; 37] = [
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6,
    0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80,
    0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
    0xFF10,
];

/// El valor de una cifra decimal (`Character.digit`), o nada.
pub(crate) fn cifra(u: u16) -> Option<u32> {
    CEROS
        .iter()
        .find(|&&z| u >= z && u < z + 10)
        .map(|&z| u32::from(u - z))
}

fn como_char(u: u16) -> Option<char> {
    char::from_u32(u32::from(u))
}

pub(crate) fn es_cifra(u: u16) -> bool {
    cifra(u).is_some()
}

pub(crate) fn es_letra(u: u16) -> bool {
    como_char(u).is_some_and(|c| c.is_alphabetic() && !c.is_numeric())
}

pub(crate) fn es_blanco(u: u16) -> bool {
    como_char(u).is_some_and(char::is_whitespace)
}

fn es_letra_o_cifra(u: u16) -> bool {
    es_letra(u) || es_cifra(u)
}

fn texto(u: &[u16]) -> String {
    String::from_utf16_lossy(u)
}

const fn u(c: char) -> u16 {
    c as u16
}

pub(crate) struct Lexico<'a> {
    s: &'a [u16],
    coma_decimal: bool,
    textos: &'a dyn TextosDeFormulas,
}

impl<'a> Lexico<'a> {
    pub fn new(s: &'a [u16], coma_decimal: bool, textos: &'a dyn TextosDeFormulas) -> Self {
        Lexico {
            s,
            coma_decimal,
            textos,
        }
    }

    fn pieza(tipo: TipoPieza, desde: usize, hasta: usize, crudo: String, valor: String) -> Pieza {
        Pieza {
            tipo,
            desde: desde as i32,
            hasta: hasta as i32,
            crudo,
            valor,
            numero: None,
        }
    }

    fn fallo(
        &self,
        clave: &str,
        datos: &[super::textos::Arg],
        desde: usize,
        hasta: usize,
    ) -> FalloDeCompilacion {
        FalloDeCompilacion {
            codigo: "E-SINTAXIS",
            mensaje: self.textos.texto(clave, datos),
            desde: desde as i32,
            hasta: hasta as i32,
        }
    }

    pub fn piezas(&self) -> Result<Vec<Pieza>, FalloDeCompilacion> {
        let s = self.s;
        let n = s.len();
        let mut r = Vec::new();
        let mut i = 0;
        while i < n {
            let c = s[i];
            if es_blanco(c) {
                i += 1;
            } else if es_cifra(c) || (c == u('.') && i + 1 < n && es_cifra(s[i + 1])) {
                i = self.numero(i, &mut r)?;
            } else if c == u('"') || c == u('“') || c == u('”') {
                i = self.texto(i, &mut r)?;
            } else if c == u('[') {
                i = self.nombre(i, &mut r)?;
            } else if es_letra(c) || c == u('_') {
                let mut j = i + 1;
                while j < n && (es_letra_o_cifra(s[j]) || s[j] == u('_')) {
                    j += 1;
                }
                let crudo = texto(&s[i..j]);
                let valor = normalizar(&crudo);
                r.push(Self::pieza(TipoPieza::Palabra, i, j, crudo, valor));
                i = j;
            } else if c == u('(') {
                r.push(Self::pieza(
                    TipoPieza::Abre,
                    i,
                    i + 1,
                    "(".into(),
                    "(".into(),
                ));
                i += 1;
            } else if c == u(')') {
                r.push(Self::pieza(
                    TipoPieza::Cierra,
                    i,
                    i + 1,
                    ")".into(),
                    ")".into(),
                ));
                i += 1;
            } else if c == u(';') {
                r.push(Self::pieza(
                    TipoPieza::Separador,
                    i,
                    i + 1,
                    ";".into(),
                    ";".into(),
                ));
                i += 1;
            } else if c == u(',') {
                if self.coma_decimal {
                    return Err(self.fallo(claves::COMA, &[], i, i + 1));
                }
                r.push(Self::pieza(
                    TipoPieza::Separador,
                    i,
                    i + 1,
                    ",".into(),
                    ",".into(),
                ));
                i += 1;
            } else {
                i = self.operador(i, &mut r)?;
            }
        }
        r.push(Self::pieza(
            TipoPieza::Fin,
            n,
            n,
            String::new(),
            String::new(),
        ));
        Ok(r)
    }

    fn numero(&self, i0: usize, r: &mut Vec<Pieza>) -> Result<usize, FalloDeCompilacion> {
        let s = self.s;
        let n = s.len();
        let mut i = i0;
        while i < n && es_cifra(s[i]) {
            i += 1;
        }
        if i < n
            && (s[i] == u('.') || (s[i] == u(',') && self.coma_decimal))
            && i + 1 < n
            && es_cifra(s[i + 1])
        {
            i += 1;
            while i < n && es_cifra(s[i]) {
                i += 1;
            }
        }
        let crudo = texto(&s[i0..i]);
        // «12abc» o «1.2.3»: lo que sigue pegado al numero no tiene sentido.
        if i < n
            && (es_letra(s[i])
                || s[i] == u('_')
                || (s[i] == u('.') && i + 1 < n && es_cifra(s[i + 1])))
        {
            let mut j = i;
            while j < n && (es_letra_o_cifra(s[j]) || s[j] == u('_') || s[j] == u('.')) {
                j += 1;
            }
            return Err(self.fallo(claves::NO_SE_ESPERABA, &[texto(&s[i0..j]).into()], i0, j));
        }
        // Las cifras de cualquier escritura valen lo suyo (`Character.digit`).
        let ascii: String = s[i0..i]
            .iter()
            .map(|&c| match cifra(c) {
                Some(d) => char::from_digit(d, 10).unwrap_or('0'),
                None => '.',
            })
            .collect();
        let ascii = if ascii.starts_with('.') {
            format!("0{ascii}")
        } else {
            ascii
        };
        let mut p = Self::pieza(TipoPieza::Numero, i0, i, crudo.clone(), crudo);
        p.numero = numeros::leer(&ascii);
        r.push(p);
        Ok(i)
    }

    fn texto(&self, i0: usize, r: &mut Vec<Pieza>) -> Result<usize, FalloDeCompilacion> {
        let s = self.s;
        let n = s.len();
        let mut sb: Vec<u16> = Vec::new();
        let mut i = i0 + 1;
        while i < n {
            let c = s[i];
            if c == u('\\') && i + 1 < n && (s[i + 1] == u('"') || s[i + 1] == u('\\')) {
                sb.push(s[i + 1]);
                i += 2;
                continue;
            }
            if c == u('"') || c == u('”') {
                r.push(Self::pieza(
                    TipoPieza::Texto,
                    i0,
                    i + 1,
                    texto(&s[i0..=i]),
                    texto(&sb),
                ));
                return Ok(i + 1);
            }
            sb.push(c);
            i += 1;
        }
        Err(self.fallo(
            claves::FALTA_COMILLAS,
            &[(i0 as i64 + 1).into()],
            i0,
            i0 + 1,
        ))
    }

    fn nombre(&self, i0: usize, r: &mut Vec<Pieza>) -> Result<usize, FalloDeCompilacion> {
        let s = self.s;
        let n = s.len();
        let mut sb: Vec<u16> = Vec::new();
        let mut i = i0 + 1;
        while i < n {
            let c = s[i];
            if c == u('\\') && i + 1 < n && (s[i + 1] == u(']') || s[i + 1] == u('\\')) {
                sb.push(s[i + 1]);
                i += 2;
                continue;
            }
            if c == u(']') {
                r.push(Self::pieza(
                    TipoPieza::Nombre,
                    i0,
                    i + 1,
                    texto(&s[i0..=i]),
                    texto(&sb),
                ));
                return Ok(i + 1);
            }
            sb.push(c);
            i += 1;
        }
        Err(self.fallo(
            claves::FALTA_CORCHETE,
            &[(i0 as i64 + 1).into()],
            i0,
            i0 + 1,
        ))
    }

    fn operador(&self, i: usize, r: &mut Vec<Pieza>) -> Result<usize, FalloDeCompilacion> {
        let s = self.s;
        if i + 1 < s.len() {
            let dos = texto(&s[i..i + 2]);
            let canonico2 = match dos.as_str() {
                "<=" => Some("<="),
                ">=" => Some(">="),
                "!=" | "<>" => Some("≠"),
                "||" => Some("o"),
                "&&" => Some("y"),
                "==" => Some("="),
                _ => None,
            };
            if let Some(c2) = canonico2 {
                r.push(Self::pieza(TipoPieza::Operador, i, i + 2, dos, c2.into()));
                return Ok(i + 2);
            }
        }
        let c = s[i];
        let canonico = match como_char(c) {
            Some(ch @ ('+' | '-' | '&' | '*' | '/' | '%' | '^' | '=' | '<' | '>')) => {
                Some(ch.to_string())
            }
            Some('−' | '–') => Some("-".into()),
            Some('×' | '·') => Some("*".into()),
            Some('÷') => Some("/".into()),
            Some('≠') => Some("≠".into()),
            Some('≤') => Some("<=".into()),
            Some('≥') => Some(">=".into()),
            Some('!') => Some("no".into()),
            _ => None,
        };
        match canonico {
            Some(v) => {
                r.push(Self::pieza(
                    TipoPieza::Operador,
                    i,
                    i + 1,
                    texto(&s[i..=i]),
                    v,
                ));
                Ok(i + 1)
            }
            None => {
                // Un caracter que no pinta nada aqui (tambien «]» suelto). Los
                // pares sustitutos se toman enteros.
                let alto = (0xD800..0xDC00).contains(&c);
                let fin = if alto && i + 1 < s.len() {
                    i + 2
                } else {
                    i + 1
                };
                Err(self.fallo(claves::NO_SE_ESPERABA, &[texto(&s[i..fin]).into()], i, fin))
            }
        }
    }
}
