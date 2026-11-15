//! `BasicFileInfo`: version, build, rutas, GUID, idioma y trabajo compartido.
//!
//! El flujo tiene dos partes (ver `docs/formato-rvt.md`):
//!
//! 1. Una cabecera binaria: un `u32` (la version del propio bloque) y
//!    cadenas UTF-16LE con su largo en `u32` delante, mezcladas con campos de
//!    un byte (por eso lo que sigue puede quedar en posicion impar).
//! 2. Un bloque de texto `Clave: valor` en UTF-16LE separado por CRLF
//!    (`Worksharing: Not enabled`, `Format: 2024`, `Build: …`). Una de las
//!    claves (`IsSingleUserCloudModel`) guarda su valor como texto de un byte
//!    terminado en NUL dentro del texto ancho, y eso corre la alineacion de lo
//!    que sigue.
//!
//! Aqui se lee el bloque de texto caminandolo en orden (sin adivinar
//! alineaciones) y, si falta algo, las cadenas de la cabecera.

/// Lo que dice `BasicFileInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InfoArchivo {
    /// Ano de la version de Revit (2016, 2024…); 0 si no se encontro.
    pub version: u32,
    /// `20230308_1635(x64)`, `Development Build`…
    pub build: Option<String>,
    /// Ruta donde se guardo por ultima vez (en la maquina de quien lo guardo).
    pub ruta_guardado: Option<String>,
    /// `Unique Document GUID`.
    pub guid: Option<String>,
    /// Idioma con el que se guardo (`ENU`, `ESP`…).
    pub idioma: Option<String>,
    /// La linea `Worksharing` tal cual (`Not enabled`, `Central`, `Local`…).
    pub trabajo_compartido: Option<String>,
    /// `true` si el modelo es de trabajo compartido (worksharing).
    pub compartido: Option<bool>,
    pub usuario: Option<String>,
    /// Ruta del modelo central (UNC, `RSN://`, nube…).
    pub ruta_central: Option<String>,
    /// `Unique Document Increments`.
    pub incrementos: Option<u32>,
    /// Todas las lineas `Clave: valor`, en orden y tal cual.
    pub propiedades: Vec<(String, String)>,
}

impl InfoArchivo {
    /// El valor de una clave (vacio = `None`).
    pub fn propiedad(&self, clave: &str) -> Option<&str> {
        self.propiedades
            .iter()
            .find(|(k, _)| k == clave)
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    }
}

fn u16_en(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

fn u32_en(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// La clave con la que siempre empieza el bloque de texto, en UTF-16LE.
fn primera_clave() -> Vec<u8> {
    "Worksharing:"
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect()
}

fn buscar(hay: &[u8], aguja: &[u8]) -> Option<usize> {
    if aguja.is_empty() || hay.len() < aguja.len() {
        return None;
    }
    hay.windows(aguja.len()).position(|w| w == aguja)
}

/// Lee el bloque `Clave: valor` empezando en `ini`.
fn bloque_de_texto(b: &[u8], ini: usize) -> Vec<(String, String)> {
    let mut lineas = Vec::new();
    let mut p = ini;
    let mut linea: Vec<u16> = Vec::new();
    let mut valor_angosto: Option<String> = None;
    let cerrar =
        |linea: &mut Vec<u16>, angosto: &mut Option<String>, out: &mut Vec<(String, String)>| {
            let t = String::from_utf16_lossy(linea);
            if let Some((k, v)) = t.split_once(':') {
                let k = k.trim();
                if !k.is_empty() && k.len() <= 120 && !k.chars().any(char::is_control) {
                    let v = angosto.take().unwrap_or_else(|| v.trim().to_string());
                    out.push((k.to_string(), v));
                }
            }
            linea.clear();
            *angosto = None;
        };
    while lineas.len() < 256 {
        let Some(u) = u16_en(b, p) else { break };
        // Un valor de un byte (`False\0`) justo despues de «: ».
        if linea.ends_with(&[u16::from(b':'), u16::from(b' ')]) && valor_angosto.is_none() {
            if let Some(fin) = b[p..].iter().take(16).position(|&x| x == 0) {
                let t = &b[p..p + fin];
                if t == b"True" || t == b"False" {
                    valor_angosto = Some(String::from_utf8_lossy(t).into_owned());
                    p += fin + 1;
                    continue;
                }
            }
        }
        p += 2;
        match u {
            0x000D => {}
            // `0x0A0D`: el CRLF de un byte del final, leido como una unidad ancha.
            0x000A | 0x0A0D => cerrar(&mut linea, &mut valor_angosto, &mut lineas),
            0 => break,
            _ => {
                if linea.len() > 4096 {
                    break;
                }
                linea.push(u);
            }
        }
    }
    if !linea.is_empty() {
        cerrar(&mut linea, &mut valor_angosto, &mut lineas);
    }
    lineas
}

/// Las cadenas con largo `u32` de la cabecera binaria, en orden.
fn cadenas_de_cabecera(b: &[u8], hasta: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut p = 4usize;
    while p + 4 <= hasta && out.len() < 64 {
        let Some(n) = u32_en(b, p) else { break };
        let n = n as usize;
        if (1..=1024).contains(&n) && p + 4 + 2 * n <= hasta {
            let unidades: Vec<u16> = (0..n).filter_map(|k| u16_en(b, p + 4 + 2 * k)).collect();
            if let Ok(s) = String::from_utf16(&unidades)
                && s.chars().all(|c| !c.is_control())
                && s.chars().any(|c| c.is_alphanumeric())
            {
                out.push(s);
                p += 4 + 2 * n;
                continue;
            }
        }
        p += 1;
    }
    out
}

fn ano_en(t: &str) -> Option<u32> {
    let b = t.as_bytes();
    (0..b.len().saturating_sub(3)).find_map(|i| {
        let w = &b[i..i + 4];
        let antes_ok = i == 0 || !b[i - 1].is_ascii_digit();
        let despues_ok = b.get(i + 4).is_none_or(|c| !c.is_ascii_digit());
        if antes_ok
            && despues_ok
            && w.iter().all(u8::is_ascii_digit)
            && (w[0] == b'2' || w[0] == b'1')
        {
            let a: u32 = std::str::from_utf8(w).ok()?.parse().ok()?;
            (1998..=2100).contains(&a).then_some(a)
        } else {
            None
        }
    })
}

/// `Autodesk Revit 2016 (Build: 20150110_1515(x64))` → `20150110_1515(x64)`.
fn build_entre_parentesis(t: &str) -> Option<String> {
    let i = t.find("Build:")? + "Build:".len();
    let resto = t[i..].trim_start();
    // Hasta el ultimo «)» que cierra el «(Build:».
    let fin = resto.rfind(')')?;
    let b = resto[..fin].trim();
    (!b.is_empty()).then(|| b.to_string())
}

fn es_guid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

/// Lee `BasicFileInfo`. Nunca falla: lo que no se encuentra queda vacio.
pub fn leer(b: &[u8]) -> InfoArchivo {
    let ini_texto = buscar(b, &primera_clave());
    let propiedades = ini_texto.map(|i| bloque_de_texto(b, i)).unwrap_or_default();
    let cabecera = cadenas_de_cabecera(b, ini_texto.unwrap_or(b.len()));
    let base = InfoArchivo {
        propiedades,
        ..Default::default()
    };
    let prop = |k: &str| base.propiedad(k).map(str::to_string);
    let mut info = InfoArchivo {
        propiedades: Vec::new(),
        ..Default::default()
    };

    let revit_build = prop("Revit Build");
    info.version = prop("Format")
        .as_deref()
        .and_then(ano_en)
        .or_else(|| revit_build.as_deref().and_then(ano_en))
        .or_else(|| cabecera.first().and_then(|s| ano_en(s)))
        .unwrap_or(0);
    info.build = prop("Build")
        .or_else(|| revit_build.as_deref().and_then(build_entre_parentesis))
        .or_else(|| {
            // Cabecera: el build va solo (2019+) o dentro del «Autodesk Revit …».
            cabecera.iter().take(3).find_map(|s| {
                if s.contains("Build:") {
                    build_entre_parentesis(s)
                } else if s.len() >= 13
                    && s.as_bytes()[8] == b'_'
                    && s[..8].bytes().all(|c| c.is_ascii_digit())
                {
                    Some(s.clone())
                } else {
                    None
                }
            })
        });
    info.ruta_guardado = prop("Last Save Path").or_else(|| {
        cabecera
            .iter()
            .find(|s| s.contains('\\') || s.contains('/'))
            .cloned()
    });
    info.guid = prop("Unique Document GUID").filter(|g| es_guid(g));
    info.idioma = prop("Locale when saved");
    info.trabajo_compartido = prop("Worksharing");
    info.compartido = info
        .trabajo_compartido
        .as_deref()
        .map(|w| !w.eq_ignore_ascii_case("Not enabled"));
    info.usuario = prop("Username");
    info.ruta_central = prop("Central Model Path");
    info.incrementos = prop("Unique Document Increments").and_then(|v| v.trim().parse().ok());
    info.propiedades = base.propiedades;
    info
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ancho(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
    }

    #[test]
    fn bloque_con_valor_angosto_y_alineacion_impar() {
        let mut b = vec![14, 0, 0, 0, 0, 4, 0, 0, 0];
        b.extend(ancho("2024"));
        b.push(0); // un campo de un byte: lo que sigue queda impar
        b.extend(b"\r\n");
        b.extend(ancho(
            "Worksharing: Not enabled\r\nFormat: 2024\r\nIsSingleUserCloudModel: ",
        ));
        b.extend(b"False\0");
        b.extend(ancho("\r\nAuthor: Autodesk Revit\r\nUnique Document GUID: 6110d753-c225-4bf1-a2cf-db67d4326c41\r\nClientAppName: RevitApplication"));
        b.extend(b"\r\n");
        let i = leer(&b);
        assert_eq!(i.version, 2024);
        assert_eq!(i.compartido, Some(false));
        assert_eq!(i.propiedad("IsSingleUserCloudModel"), Some("False"));
        assert_eq!(i.propiedad("Author"), Some("Autodesk Revit"));
        assert_eq!(
            i.guid.as_deref(),
            Some("6110d753-c225-4bf1-a2cf-db67d4326c41")
        );
        assert_eq!(i.propiedad("ClientAppName"), Some("RevitApplication"));
    }

    #[test]
    fn build_de_2016() {
        assert_eq!(
            build_entre_parentesis("Autodesk Revit 2016 (Build: 20150110_1515(x64))").as_deref(),
            Some("20150110_1515(x64)")
        );
        assert_eq!(
            ano_en("Autodesk Revit 2016 (Build: 20150110_1515(x64))"),
            Some(2016)
        );
    }
}
