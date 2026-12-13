//! **Las hojas de calculo alternativas** (`.ods`, `.ots`, `.fods`, `.xlsb`;
//! Android `HojasAntiguas.kt` y `LibroPlano.kt`), como copia `.xlsx` para el
//! visor de hojas de siempre (`pindesk-hojas`): asi se ven igual que un Excel
//! (celdas unidas, anchos, fechas con su formato, estilos, varias hojas, las
//! formulas con su ultimo valor) y heredan zoom, busqueda y anotaciones.
//!
//! Que es lo dicen sus primeros bytes: un ZIP con `content.xml`
//! (OpenDocument), con `xl/workbook.bin` (Excel binario) o con
//! `xl/workbook.xml` (un `.xlsx` renombrado, que se usa tal cual); un archivo
//! compuesto con `Workbook` (un `.xls` renombrado, tal cual); un XML suelto,
//! la hoja plana.

pub(crate) mod ods;
pub(crate) mod xlsb;
pub(crate) mod xlsx;

use std::io::Read;
use std::path::Path;

use crate::Motivo;
use crate::zipeo::Zip;

pub use ods::formula_a_excel;
pub use xlsx::{columna, nombres_validos};

/// Los que se ven como una hoja (los demas de hojas, `.xls` y `.xlsx`, ya
/// los abre el visor tal cual).
pub const EXTENSIONES: &[&str] = &["ods", "ots", "fods", "xlsb"];

/// El tope de lo que se lee entero en memoria.
const TOPE: u64 = 256 * 1024 * 1024;

/// **Un libro de hojas leido de un formato alternativo**, en la forma
/// pequena y comun que se escribe como `.xlsx`.
///
/// Las formulas van **con su ultimo valor** ([`CeldaDeHoja::valor`]): el que
/// guardo la aplicacion que hizo el archivo. Su texto
/// ([`CeldaDeHoja::formula`], ya en sintaxis de Excel) es opcional y solo
/// informa.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibroPlano {
    pub hojas: Vec<HojaPlana>,
    pub de1904: bool,
    pub letra_por_defecto: Letra,
}

impl LibroPlano {
    /// El texto de todas las hojas (para el indice del asistente y la
    /// busqueda).
    pub fn texto_llano(&self) -> String {
        let mut s = String::new();
        for h in &self.hojas {
            if !s.is_empty() {
                s.push_str("\n\n");
            }
            s.push_str(&h.nombre);
            s.push('\n');
            let mut orden: Vec<&CeldaDeHoja> = h.celdas.iter().collect();
            orden.sort_by_key(|c| (c.fila, c.col));
            let mut fila = -1i64;
            for c in orden {
                let Some(t) = c.valor.texto() else { continue };
                if i64::from(c.fila) != fila {
                    if fila >= 0 {
                        s.push('\n');
                    }
                    fila = i64::from(c.fila);
                } else {
                    s.push('\t');
                }
                s.push_str(&t);
            }
        }
        s
    }
}

/// `anchos`: columna → ancho en caracteres de Excel; `altos`: fila → alto en
/// puntos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HojaPlana {
    pub nombre: String,
    pub celdas: Vec<CeldaDeHoja>,
    pub anchos: std::collections::BTreeMap<u32, f64>,
    pub altos: std::collections::BTreeMap<u32, f64>,
    pub unidas: Vec<Rango>,
    pub ocultas: std::collections::BTreeSet<u32>,
    pub filas_ocultas: std::collections::BTreeSet<u32>,
    pub ancho_por_defecto: Option<f64>,
    pub oculta: bool,
}

/// Desde 0, ambos extremos incluidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rango {
    pub fila0: u32,
    pub col0: u32,
    pub fila1: u32,
    pub col1: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CeldaDeHoja {
    pub fila: u32,
    pub col: u32,
    pub valor: Valor,
    pub estilo: std::sync::Arc<EstiloDeHoja>,
    pub formula: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Numero(f64),
    Texto(String),
    Logico(bool),
    Error(String),
    /// Una celda sin nada pero con formato (un relleno, un borde).
    Vacia,
}

impl Valor {
    pub fn texto(&self) -> Option<String> {
        match self {
            Valor::Numero(v) => Some(num(*v)),
            Valor::Texto(v) => (!v.is_empty()).then(|| v.clone()),
            Valor::Logico(v) => Some(if *v { "TRUE" } else { "FALSE" }.to_string()),
            Valor::Error(v) => Some(v.clone()),
            Valor::Vacia => None,
        }
    }
}

/// Un numero como lo escribe el `.xlsx`: sin `.0` si es entero, sin
/// exponente.
pub(crate) fn num(d: f64) -> String {
    if d == d.floor() && d.abs() < 1e15 {
        format!("{}", d as i64)
    } else {
        format!("{d}")
    }
}

/// Un color como lo dice el `.xlsx`: `rgb` (`RRGGBB`), o uno del tema
/// (`tema`, con `tono`) o de la paleta (`indice`), que se copian tal cual
/// del `.xlsb`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ColorDeHoja {
    pub rgb: Option<u32>,
    pub tema: Option<u32>,
    pub tono: f64,
    pub indice: Option<u32>,
}

impl ColorDeHoja {
    pub fn de_rgb(rgb: u32) -> Self {
        ColorDeHoja {
            rgb: Some(rgb),
            ..Default::default()
        }
    }

    /// Una clave para no repetir colores iguales (los `f64` no son `Eq`).
    fn clave(&self) -> (Option<u32>, Option<u32>, u64, Option<u32>) {
        (self.rgb, self.tema, self.tono.to_bits(), self.indice)
    }

    pub(crate) fn atributos(&self) -> String {
        if let Some(rgb) = self.rgb {
            format!("rgb=\"FF{:06X}\"", rgb & 0xFF_FFFF)
        } else if let Some(t) = self.tema {
            if self.tono != 0.0 {
                format!("theme=\"{t}\" tint=\"{}\"", self.tono)
            } else {
                format!("theme=\"{t}\"")
            }
        } else if let Some(i) = self.indice {
            format!("indexed=\"{i}\"")
        } else {
            "auto=\"1\"".to_string()
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Letra {
    pub nombre: Option<String>,
    pub tamano: Option<f64>,
    pub negrita: bool,
    pub cursiva: bool,
    pub subrayado: bool,
    pub tachado: bool,
    pub color: Option<ColorDeHoja>,
}

impl Letra {
    fn clave(&self) -> String {
        format!(
            "{:?}|{:?}|{}{}{}{}|{:?}",
            self.nombre,
            self.tamano.map(f64::to_bits),
            self.negrita,
            self.cursiva,
            self.subrayado,
            self.tachado,
            self.color.map(|c| c.clave())
        )
    }
}

/// `horizontal`: `left`, `center`, `right`, `justify` o `None` (general).
/// `vertical`: `top`, `center` o `None` (abajo).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EstiloDeHoja {
    pub letra: Option<Letra>,
    pub relleno: Option<ColorDeHoja>,
    /// Bordes finos: 1 izquierda, 2 derecha, 4 arriba, 8 abajo.
    pub bordes: u8,
    pub horizontal: Option<&'static str>,
    pub vertical: Option<&'static str>,
    pub ajustar: bool,
    /// El codigo de formato de numero de Excel (`dd/mm/yyyy`, `0.00%`…);
    /// `None`: General.
    pub formato: Option<String>,
}

impl EstiloDeHoja {
    pub(crate) fn clave(&self) -> String {
        format!(
            "{}|{:?}|{}|{:?}|{:?}|{}|{:?}",
            self.letra.as_ref().map(Letra::clave).unwrap_or_default(),
            self.relleno.map(|c| c.clave()),
            self.bordes,
            self.horizontal,
            self.vertical,
            self.ajustar,
            self.formato
        )
    }

    pub fn es_ninguno(&self) -> bool {
        *self == EstiloDeHoja::default()
    }
}

/// Fechas y horas como numero de serie de Excel (dias desde el
/// 30-dic-1899, con el falso 29-feb-1900).
pub mod serie_de_fecha {
    /// Los dias desde el 1-ene-1970 de una fecha del calendario gregoriano
    /// (el algoritmo «days from civil» de H. Hinnant).
    fn dias_civiles(a: i64, m: i64, d: i64) -> i64 {
        let a = if m <= 2 { a - 1 } else { a };
        let era = if a >= 0 { a } else { a - 399 } / 400;
        let ae = a - era * 400;
        let mp = (m + 9) % 12;
        let dia_del_ano = (153 * mp + 2) / 5 + d - 1;
        let de_era = ae * 365 + ae / 4 - ae / 100 + dia_del_ano;
        era * 146_097 + de_era - 719_468
    }

    fn digitos(s: &str, n: usize) -> Option<(i64, &str)> {
        if s.len() < n || !s.as_bytes()[..n].iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some((s[..n].parse().ok()?, &s[n..]))
    }

    /// `2026-03-14`, `2026-03-14T10:30:00(.5)` → numero de serie; `None` si
    /// no se entiende.
    pub fn de_iso(s: &str) -> Option<f64> {
        let s = s.trim();
        let (negativo, r) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s),
        };
        let fin_ano = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
        if !(4..=9).contains(&fin_ano) {
            return None;
        }
        let mut a: i64 = r[..fin_ano].parse().ok()?;
        if negativo {
            a = -a;
        }
        let r = r[fin_ano..].strip_prefix('-')?;
        let (me, r) = digitos(r, 2)?;
        let r = r.strip_prefix('-')?;
        let (d, r) = digitos(r, 2)?;
        if !(1..=12).contains(&me) || !(1..=31).contains(&d) {
            return None;
        }
        // Como `LocalDate.of`: un dia que no existe en ese mes no vale.
        let largo_mes =
            dias_civiles(if me == 12 { a + 1 } else { a }, me % 12 + 1, 1) - dias_civiles(a, me, 1);
        if d > largo_mes {
            return None;
        }
        let dias = dias_civiles(a, me, d) - dias_civiles(1899, 12, 30);
        let (mut h, mut mi, mut se, mut frac) = (0i64, 0i64, 0i64, 0f64);
        if let Some(t) = r.strip_prefix('T')
            && let Some((hh, t)) = digitos(t, 2)
            && let Some(t) = t.strip_prefix(':')
            && let Some((mm, t)) = digitos(t, 2)
        {
            h = hh;
            mi = mm;
            if let Some(t) = t.strip_prefix(':')
                && let Some((ss, t)) = digitos(t, 2)
            {
                se = ss;
                if let Some(t) = t.strip_prefix(['.', ','])
                    && let fin = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len())
                    && fin > 0
                {
                    frac = format!("0.{}", &t[..fin]).parse().unwrap_or(0.0);
                }
            }
        }
        Some(dias as f64 + ((h * 3600 + mi * 60 + se) as f64 + frac) / 86400.0)
    }

    /// `PT10H30M00S` (o `P1DT2H`) → fraccion de dia; `None` si no se
    /// entiende.
    pub fn de_duracion(s: &str) -> Option<f64> {
        let t = s.trim();
        let (negativo, r) = match t.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, t),
        };
        let mut r = r.strip_prefix('P')?;
        let mut d = 0.0;
        let (mut h, mut mi, mut se) = (0.0, 0.0, 0.0);
        let numero = |r: &str, decimales: bool| -> Option<(f64, usize)> {
            let fin = r
                .find(|c: char| !(c.is_ascii_digit() || (decimales && (c == '.' || c == ','))))
                .unwrap_or(r.len());
            if fin == 0 {
                return None;
            }
            Some((r[..fin].replace(',', ".").parse().ok()?, fin))
        };
        if let Some((v, n)) = numero(r, false)
            && r[n..].starts_with('D')
        {
            d = v;
            r = &r[n + 1..];
        }
        if let Some(mut x) = r.strip_prefix('T') {
            if let Some((v, n)) = numero(x, false)
                && x[n..].starts_with('H')
            {
                h = v;
                x = &x[n + 1..];
            }
            if let Some((v, n)) = numero(x, false)
                && x[n..].starts_with('M')
            {
                mi = v;
                x = &x[n + 1..];
            }
            if let Some((v, n)) = numero(x, true)
                && x[n..].starts_with('S')
            {
                se = v;
                x = &x[n + 1..];
            }
            r = x;
        }
        if !r.is_empty() {
            return None;
        }
        let v = d + (h * 3600.0 + mi * 60.0 + se) / 86400.0;
        Some(if negativo { -v } else { v })
    }
}

/// Lo leido: el libro y el tema del original; o, si ya es un Excel con otro
/// nombre, la extension con la que se copia tal cual (`xlsx`, `xls`).
pub struct LeidoHoja {
    pub libro: Option<LibroPlano>,
    pub tema: Option<Vec<u8>>,
    pub copiar_como: Option<&'static str>,
}

impl LeidoHoja {
    fn libro(l: LibroPlano) -> Self {
        LeidoHoja {
            libro: Some(l),
            tema: None,
            copiar_como: None,
        }
    }

    fn copia(ext: &'static str) -> Self {
        LeidoHoja {
            libro: None,
            tema: None,
            copiar_como: Some(ext),
        }
    }
}

/// Lee una hoja alternativa por sus primeros bytes.
pub fn leer(archivo: &Path) -> Result<LeidoHoja, Motivo> {
    let meta = std::fs::metadata(archivo).map_err(|_| Motivo::Danado)?;
    if !meta.is_file() {
        return Err(Motivo::Danado);
    }
    if meta.len() > TOPE {
        return Err(Motivo::Grande);
    }
    let cabeza = crate::cabeza(archivo, 8);
    if cabeza.starts_with(b"PK") {
        return de_zip(&mut Zip::abrir(archivo)?);
    }
    if pindesk_hojas::cfb::es_cfb(&cabeza) {
        let b = std::fs::read(archivo).map_err(|_| Motivo::Danado)?;
        let cfb = pindesk_hojas::cfb::Cfb::abrir(&b).map_err(|_| Motivo::Danado)?;
        // Un Office moderno con contrasena tambien es un archivo compuesto.
        if cfb.tiene_flujo("EncryptionInfo") || cfb.tiene_flujo("EncryptedPackage") {
            return Err(Motivo::Cifrado);
        }
        if cfb.tiene_flujo("Workbook") || cfb.tiene_flujo("Book") {
            return Ok(LeidoHoja::copia("xls"));
        }
        return Err(Motivo::Danado);
    }
    let mut b = Vec::new();
    std::fs::File::open(archivo)
        .and_then(|f| f.take(TOPE + 1).read_to_end(&mut b))
        .map_err(|_| Motivo::Danado)?;
    Ok(LeidoHoja::libro(ods::leer(&b, None)?))
}

fn de_zip(z: &mut Zip) -> Result<LeidoHoja, Motivo> {
    if z.existe("xl/workbook.bin") {
        let (libro, tema) = xlsb::libro(z)?;
        return Ok(LeidoHoja {
            libro: Some(libro),
            tema,
            copiar_como: None,
        });
    }
    if z.existe("xl/workbook.xml") {
        return Ok(LeidoHoja::copia("xlsx"));
    }
    if z.existe("content.xml") {
        if let Some(m) = z.parte("META-INF/manifest.xml")?
            && crate::contiene(&m, b"encryption-data")
        {
            return Err(Motivo::Cifrado);
        }
        let contenido = z.parte("content.xml")?.ok_or(Motivo::Danado)?;
        let estilos = z.parte("styles.xml")?;
        return Ok(LeidoHoja::libro(ods::leer(&contenido, estilos.as_deref())?));
    }
    Err(Motivo::Danado)
}

/// Escribe `archivo` como `.xlsx` (o lo copia tal cual si ya es un Excel)
/// en `carpeta` con el nombre `base`, y devuelve la copia.
pub fn convertir(archivo: &Path, carpeta: &Path, base: &str) -> Result<std::path::PathBuf, Motivo> {
    let leido = leer(archivo)?;
    let ext = leido.copiar_como.unwrap_or("xlsx");
    crate::escribir_copia(carpeta, base, ext, |f| match &leido.libro {
        None => {
            let mut o = std::fs::File::open(archivo)?;
            std::io::copy(&mut o, f).map(|_| ())
        }
        Some(l) => xlsx::escribir(l, f, leido.tema.as_deref()),
    })
}

/// El texto de todas las hojas (para el indice del asistente), o `None` si
/// no se pudo leer.
pub fn texto(archivo: &Path) -> Option<String> {
    leer(archivo).ok()?.libro.map(|l| l.texto_llano())
}
