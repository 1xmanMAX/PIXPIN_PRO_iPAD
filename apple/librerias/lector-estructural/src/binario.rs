//! **Los binarios de CSI** (`.sdb` de SAP2000, `.edb` de ETABS; también `.fdb` de SAFE y `.bdb` de CSiBridge): lo
//! que se puede leer de ellos sin el programa. Visto en archivos reales (ver `docs/modelos-estructurales.md`):
//!
//! - **Cabecera de 48 bytes**: tres textos ASCII de 16 bytes rellenos con espacios: el programa («SAP2000»,
//!   «ETABS 2015»), su versión («17.0.0», «15.11») y su compilación («17.00», «15.2.0»).
//! - **Desde SAP2000 v15 / ETABS 2013 aprox.**: un entero de 4 bytes (little-endian) con el largo de una
//!   **miniatura PNG** (120 × 120) que va justo detrás; y después, hasta el final, **un gzip** con el modelo en una
//!   serialización binaria propia de CSI (textos con su largo delante, nombres de clase como `S_POINTOBJECTS`,
//!   reales de 8 bytes). Ni tablas de texto ni una base de datos: la disposición de cada objeto cambia con la
//!   versión y no está documentada.
//! - **Las versiones antiguas** (ETABS 9.x) no llevan miniatura ni compresión: tras la cabecera viene directamente
//!   el binario.
//!
//! Por eso de estos archivos solo se dice **qué programa y versión** los guardó y se da **su miniatura**; para ver
//! el modelo hay que exportarlo a texto desde el programa (`.s2k`, `.e2k`).

/// Lo que dice la cabecera de un binario de CSI.
#[derive(Debug, Clone, PartialEq)]
pub struct InfoBinario {
    /// «SAP2000», «ETABS 2015»…
    pub programa: String,
    pub version: String,
    pub compilacion: String,
    /// La miniatura PNG, si la trae.
    pub miniatura: Option<Vec<u8>>,
    /// Si el modelo va comprimido con gzip tras la miniatura (los de 2013 en adelante).
    pub comprimido: bool,
}

impl InfoBinario {
    /// «SAP2000 17.0.0».
    pub fn texto(&self) -> String {
        let v = if self.version.is_empty() {
            &self.compilacion
        } else {
            &self.version
        };
        format!("{} {}", self.programa, v).trim().to_string()
    }
}

const PROGRAMAS: [&str; 6] = ["SAP2000", "ETABS", "SAFE", "CSIBRIDGE", "CSICOL", "PERFORM"];

/// **La cabecera de un binario de CSI**, o `None` si los bytes no lo son.
pub fn identificar(b: &[u8]) -> Option<InfoBinario> {
    if b.len() < 48 {
        return None;
    }
    let campo = |k: usize| -> Option<String> {
        let t = &b[k * 16..k * 16 + 16];
        t.iter()
            .all(|c| (0x20..0x7f).contains(c) || *c == 0)
            .then(|| {
                String::from_utf8_lossy(t)
                    .trim_matches(|c: char| c == ' ' || c == '\0')
                    .to_string()
            })
    };
    let programa = campo(0)?;
    let u = programa.to_ascii_uppercase();
    if !PROGRAMAS.iter().any(|p| u.starts_with(p)) {
        return None;
    }
    let version = campo(1).unwrap_or_default();
    let compilacion = campo(2).unwrap_or_default();
    let mut miniatura = None;
    let mut comprimido = false;
    if b.len() >= 60 {
        let n = u32::from_le_bytes([b[48], b[49], b[50], b[51]]) as usize;
        let png = &b[52..];
        if n >= 8
            && n <= png.len()
            && png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
        {
            miniatura = Some(png[..n].to_vec());
            let resto = &png[n..];
            comprimido = resto.starts_with(&[0x1F, 0x8B]);
        }
    }
    Some(InfoBinario {
        programa,
        version,
        compilacion,
        miniatura,
        comprimido,
    })
}

/// Las extensiones de los binarios de CSI (y la de Robot, que tampoco se lee).
pub fn es_extension_binaria(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "sdb" | "edb" | "fdb" | "bdb" | "rtd"
    )
}

/// **Cómo exportarlo a texto**, en español (la app lo dice en su idioma).
pub fn como_exportar(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "edb" => "En ETABS: Archivo › Exportar › Archivo de texto ETABS .e2k, y abre ese .e2k",
        "fdb" => "En SAFE: Archivo › Exportar › Archivo de texto SAFE .f2k, y abre ese .f2k",
        "bdb" => "En CSiBridge: Archivo › Exportar › Archivo de texto .b2k, y abre ese .b2k",
        "rtd" => "En Robot: Archivo › Guardar como › archivo de texto .str, y abre ese .str",
        _ => "En SAP2000: Archivo › Exportar › SAP2000 .s2k archivo de texto, y abre ese .s2k",
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cabecera(p: &str, v: &str, c: &str) -> Vec<u8> {
        let mut b = Vec::new();
        for t in [p, v, c] {
            let mut x = t.as_bytes().to_vec();
            x.resize(16, b' ');
            b.extend(x);
        }
        b
    }

    #[test]
    fn una_cabecera_con_miniatura() {
        let mut b = cabecera("SAP2000", "19.2.0", "19.20");
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];
        b.extend((png.len() as u32).to_le_bytes());
        b.extend(png);
        b.extend([0x1F, 0x8B, 8, 0]);
        let i = identificar(&b).unwrap();
        assert_eq!(i.texto(), "SAP2000 19.2.0");
        assert_eq!(i.miniatura.as_deref(), Some(&png[..]));
        assert!(i.comprimido);
    }

    #[test]
    fn una_antigua_y_lo_que_no_es() {
        let mut b = cabecera("ETABS", "9.60", "9.6.0");
        b.extend([9, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let i = identificar(&b).unwrap();
        assert_eq!(i.programa, "ETABS");
        assert!(i.miniatura.is_none() && !i.comprimido);
        assert!(
            identificar(b"no soy un modelo de CSI, solo texto suelto que ocupa 48+ bytes......")
                .is_none()
        );
        assert!(identificar(&[0u8; 10]).is_none());
        // Un largo de miniatura que se sale del archivo no se sigue.
        let mut b = cabecera("ETABS 2016", "16.0.0", "16");
        b.extend(u32::MAX.to_le_bytes());
        b.extend([0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert!(identificar(&b).unwrap().miniatura.is_none());
    }
}
