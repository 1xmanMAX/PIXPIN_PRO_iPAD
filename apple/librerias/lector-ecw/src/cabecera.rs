//! La cabecera fija, la tabla de niveles y la georreferencia (especificación §3, §4 y §11).

use crate::error::{corrupto, Error, Resultado};

/// Topes contra archivos maliciosos (especificación §13): no reservar memoria absurda.
pub const MAX_LADO: u32 = 1 << 31;
pub const MAX_NIVELES: u8 = 31;
pub const MAX_BANDAS: u16 = 64;
/// Coeficientes de un bloque entero (todas las bandas y subbandas): 4 M (8 MB en i16).
pub const MAX_COEFICIENTES_BLOQUE: u64 = 4 << 20;

/// Cómo se guarda el color (byte 3 de la cabecera).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatoColor {
    /// 0: sin interpretación (se trata como multibanda).
    Ninguno,
    /// 1: una banda de grises.
    Gris,
    /// 2: Y, U, V (YCbCr de JPEG sin desplazamiento), de una imagen RGB.
    Yuv,
    /// 3: varias bandas independientes.
    Multibanda,
}

/// Las unidades de la celda (byte 24 de la cabecera v2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unidades {
    Invalida,
    Metros,
    Grados,
    PiesUs,
    Desconocida,
}

impl Unidades {
    fn de(b: u8) -> Self {
        match b {
            1 => Unidades::Metros,
            2 => Unidades::Grados,
            3 => Unidades::PiesUs,
            0 => Unidades::Invalida,
            _ => Unidades::Desconocida,
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Unidades::Invalida => "invalida",
            Unidades::Metros => "metros",
            Unidades::Grados => "grados",
            Unidades::PiesUs => "pies-us",
            Unidades::Desconocida => "desconocida",
        }
    }
}

/// Dónde cae la imagen (especificación §11): afín sin rotación desde la esquina superior izquierda del píxel (0, 0).
#[derive(Clone, Debug, PartialEq)]
pub struct Georreferencia {
    pub unidades: Unidades,
    /// Unidades de mapa por píxel a lo ancho.
    pub celda_x: f64,
    /// Unidades de mapa por píxel a lo alto; negativa (norte arriba). Si el archivo la trae positiva se da la vuelta.
    pub celda_y: f64,
    pub origen_x: f64,
    pub origen_y: f64,
    /// Nombre del datum de ER Mapper (`WGS84`, `NAD83`…).
    pub datum: String,
    /// Nombre de la proyección de ER Mapper (`NUTM30`, `SUTM19`, `GEODETIC`, `RAW`, `LOCAL`…).
    pub proyeccion: String,
}

impl Georreferencia {
    /// La que vale cuando el archivo no dice nada (ECW v1).
    pub fn por_defecto() -> Self {
        Georreferencia {
            unidades: Unidades::Metros,
            celda_x: 1.0,
            celda_y: -1.0,
            origen_x: 0.0,
            origen_y: 0.0,
            datum: "RAW".into(),
            proyeccion: "RAW".into(),
        }
    }

    /// Si sirve para colocar la imagen: números finitos, celda no nula y que no sea la de por defecto
    /// (celda 1, origen 0 con proyección RAW/LOCAL, que es «sin georreferencia»).
    pub fn es_util(&self) -> bool {
        let finitos = [self.celda_x, self.celda_y, self.origen_x, self.origen_y]
            .iter()
            .all(|v| v.is_finite());
        if !finitos || self.celda_x == 0.0 || self.celda_y == 0.0 {
            return false;
        }
        let local = matches!(
            self.proyeccion.to_ascii_uppercase().as_str(),
            "" | "RAW" | "LOCAL"
        );
        let trivial = self.celda_x.abs() == 1.0
            && self.celda_y.abs() == 1.0
            && self.origen_x == 0.0
            && self.origen_y == 0.0;
        !(local && trivial)
    }

    /// El código EPSG, si el par datum/proyección es uno de los conocidos (UTM y geográficas con WGS84; UTM norte
    /// con NAD83). Para el resto, `None`: se muestra el par en texto.
    pub fn epsg(&self) -> Option<u32> {
        let d = self.datum.trim().to_ascii_uppercase();
        let p = self.proyeccion.trim().to_ascii_uppercase();
        if p == "GEODETIC" {
            return match d.as_str() {
                "WGS84" => Some(4326),
                "NAD83" => Some(4269),
                _ => None,
            };
        }
        let (norte, huso) = if let Some(z) = p.strip_prefix("NUTM") {
            (true, z)
        } else {
            (false, p.strip_prefix("SUTM")?)
        };
        let huso: u32 = huso.parse().ok().filter(|z| (1..=60).contains(z))?;
        match (d.as_str(), norte) {
            ("WGS84", true) => Some(32600 + huso),
            ("WGS84", false) => Some(32700 + huso),
            ("NAD83", true) if huso <= 23 => Some(26900 + huso),
            _ => None,
        }
    }
}

/// Un nivel de la pirámide (especificación §4): el tamaño de sus subbandas y el paso de cuantización por banda.
#[derive(Clone, Debug)]
pub struct Nivel {
    pub ancho: u32,
    pub alto: u32,
    pub pasos: Vec<u32>,
    /// Bloques a lo ancho y a lo alto en este nivel.
    pub bloques_x: u32,
    pub bloques_y: u32,
    /// El número del primer bloque del nivel en la tabla.
    pub primer_bloque: u64,
}

/// Todo lo que dice la cabecera.
#[derive(Clone, Debug)]
pub struct Info {
    pub version: u8,
    pub color: FormatoColor,
    pub ancho: u32,
    pub alto: u32,
    pub bandas: u16,
    pub escala: u16,
    pub bloque_ancho: u16,
    pub bloque_alto: u16,
    /// Tasa de compresión objetivo (informativa; 0 en v1).
    pub tasa: u16,
    pub niveles: Vec<Nivel>,
    pub georreferencia: Georreferencia,
    /// Número total de bloques.
    pub bloques: u64,
}

impl Info {
    /// Las resoluciones que se pueden pedir sin reescalar, de la más pequeña (0: el LL del nivel 0) a la completa
    /// (`niveles.len()`).
    pub fn resoluciones(&self) -> Vec<(u32, u32)> {
        (0..=self.niveles.len())
            .map(|r| self.tam_resolucion(r))
            .collect()
    }

    /// El tamaño de la resolución `r` (ver [`Info::resoluciones`]); la completa si `r` se pasa.
    pub fn tam_resolucion(&self, r: usize) -> (u32, u32) {
        match self.niveles.get(r) {
            Some(n) => (n.ancho, n.alto),
            None => (self.ancho, self.alto),
        }
    }

    /// Las subbandas de un bloque del nivel `k`, por banda: 4 en el nivel 0 (LL, LH, HL, HH), 3 en los demás.
    pub fn subbandas(&self, k: usize) -> usize {
        if k == 0 {
            4
        } else {
            3
        }
    }

    /// La georreferencia de la resolución `r`: el mismo origen, con la celda a su escala.
    pub fn georreferencia_de(&self, r: usize) -> Georreferencia {
        let (w, h) = self.tam_resolucion(r);
        let mut g = self.georreferencia.clone();
        g.celda_x *= self.ancho as f64 / w.max(1) as f64;
        g.celda_y *= self.alto as f64 / h.max(1) as f64;
        g
    }
}

pub(crate) fn u16_be(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}
pub(crate) fn u32_be(b: &[u8], i: usize) -> u32 {
    u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
pub(crate) fn u64_le(b: &[u8], i: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[i..i + 8]);
    u64::from_le_bytes(a)
}
fn f64_le(b: &[u8], i: usize) -> f64 {
    f64::from_bits(u64_le(b, i))
}
fn texto(b: &[u8]) -> String {
    let fin = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b[..fin]
        .iter()
        .map(|&c| {
            if (0x20..0x7f).contains(&c) {
                c as char
            } else {
                '?'
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Lo que mide la parte fija de la cabecera de cada versión.
pub(crate) fn largo_fijo(version: u8) -> usize {
    if version >= 2 {
        22 + 67
    } else {
        22
    }
}

/// Mira los primeros bytes: la firma y la versión. Para v3 da [`Error::VersionNoSoportada`] sin leer nada más.
pub(crate) fn version(b: &[u8]) -> Resultado<u8> {
    if b.len() < 2 || b[0] != 0x65 {
        return Err(Error::NoEsEcw);
    }
    match b[1] {
        1 | 2 => Ok(b[1]),
        v => Err(Error::VersionNoSoportada(v)),
    }
}

/// La parte fija (22 bytes, más los 67 de la v2). Devuelve la info sin niveles.
pub(crate) fn fija(b: &[u8]) -> Resultado<Info> {
    let version = version(b)?;
    if b.len() < largo_fijo(version) {
        return corrupto("la cabecera está cortada");
    }
    if b[2] != 1 {
        return Err(Error::NoSoportado(format!("formato de bloques {}", b[2])));
    }
    let color = match b[3] {
        0 => FormatoColor::Ninguno,
        1 => FormatoColor::Gris,
        2 => FormatoColor::Yuv,
        3 => FormatoColor::Multibanda,
        c => return Err(Error::NoSoportado(format!("formato de color {c}"))),
    };
    let niveles = b[4];
    if b[5] != 4 {
        return Err(Error::NoSoportado(format!("{} subbandas por nivel", b[5])));
    }
    let ancho = u32_be(b, 6);
    let alto = u32_be(b, 10);
    let bandas = u16_be(b, 14);
    let escala = u16_be(b, 16);
    let bloque_ancho = u16_be(b, 18);
    let bloque_alto = u16_be(b, 20);
    if niveles == 0
        || bandas == 0
        || escala == 0
        || bloque_ancho == 0
        || bloque_alto == 0
        || ancho < 2
        || alto < 2
    {
        return corrupto("cabecera con ceros donde no puede haberlos");
    }
    if niveles > MAX_NIVELES || bandas > MAX_BANDAS || ancho > MAX_LADO || alto > MAX_LADO {
        return Err(Error::Limite(format!(
            "{ancho}×{alto}, {bandas} bandas, {niveles} niveles"
        )));
    }
    if color == FormatoColor::Yuv && bandas < 3 {
        return corrupto("YUV con menos de 3 bandas");
    }
    let coef = bandas as u64 * 4 * bloque_ancho as u64 * bloque_alto as u64;
    if coef > MAX_COEFICIENTES_BLOQUE {
        return Err(Error::Limite(format!(
            "bloques de {bloque_ancho}×{bloque_alto} con {bandas} bandas"
        )));
    }
    let (tasa, georreferencia) = if version >= 2 {
        let mut g = Georreferencia {
            unidades: Unidades::de(b[24]),
            celda_x: f64_le(b, 25),
            celda_y: f64_le(b, 33),
            origen_x: f64_le(b, 41),
            origen_y: f64_le(b, 49),
            datum: texto(&b[57..73]),
            proyeccion: texto(&b[73..89]),
        };
        // Como GDAL: una celda Y positiva se toma como negativa (imagen con el norte arriba).
        if g.celda_y > 0.0 {
            g.celda_y = -g.celda_y;
        }
        (u16_be(b, 22), g)
    } else {
        (0, Georreferencia::por_defecto())
    };
    Ok(Info {
        version,
        color,
        ancho,
        alto,
        bandas,
        escala,
        bloque_ancho,
        bloque_alto,
        tasa,
        niveles: Vec::with_capacity(niveles as usize),
        georreferencia,
        bloques: 0,
    })
}

/// Lo que ocupa la tabla de niveles de `info` (sin leerla aún).
pub(crate) fn largo_niveles(n: u8, bandas: u16) -> usize {
    n as usize * (9 + 4 * bandas as usize)
}

/// Lee la tabla de niveles (`b` empieza en el primer registro) y comprueba que la pirámide es coherente:
/// cada nivel mide la mitad (hacia arriba) del siguiente y el último, la mitad de la imagen.
pub(crate) fn niveles(info: &mut Info, n: u8, b: &[u8]) -> Resultado<()> {
    let nb = info.bandas as usize;
    let reg = 9 + 4 * nb;
    if b.len() < n as usize * reg {
        return corrupto("la tabla de niveles está cortada");
    }
    let bx = info.bloque_ancho as u64;
    let by = info.bloque_alto as u64;
    let mut primero = 0u64;
    for k in 0..n as usize {
        let r = &b[k * reg..(k + 1) * reg];
        if r[0] as usize != k {
            return corrupto(format!("el nivel {k} dice ser el {}", r[0]));
        }
        let ancho = u32_be(r, 1);
        let alto = u32_be(r, 5);
        if ancho == 0 || alto == 0 || ancho >= info.ancho || alto >= info.alto {
            return corrupto(format!("el nivel {k} mide {ancho}×{alto}"));
        }
        let pasos: Vec<u32> = (0..nb).map(|i| u32_be(r, 9 + 4 * i)).collect();
        let bloques_x = (ancho as u64).div_ceil(bx);
        let bloques_y = (alto as u64).div_ceil(by);
        info.niveles.push(Nivel {
            ancho,
            alto,
            pasos,
            bloques_x: bloques_x as u32,
            bloques_y: bloques_y as u32,
            primer_bloque: primero,
        });
        primero = primero
            .checked_add(bloques_x * bloques_y)
            .ok_or_else(|| Error::Limite("demasiados bloques".into()))?;
    }
    for k in 0..n as usize {
        let (w, h) = (info.niveles[k].ancho, info.niveles[k].alto);
        let (sw, sh) = info.tam_resolucion(k + 1);
        if w != sw.div_ceil(2) || h != sh.div_ceil(2) {
            return corrupto(format!(
                "el nivel {k} ({w}×{h}) no es la mitad del siguiente ({sw}×{sh})"
            ));
        }
    }
    info.bloques = primero;
    Ok(())
}
