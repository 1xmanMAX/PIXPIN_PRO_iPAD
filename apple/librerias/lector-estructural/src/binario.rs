//! **Los modelos binarios**: los de CSI (`.sdb` de SAP2000, `.edb` de ETABS, `.fdb` de SAFE, `.bdb` de CSiBridge y
//! sus copias `.sbk`, `.ebk`, `.fbk`, `.bbk`), Robot (`.rtd`), CYPECAD (`.c3e`, `.cyp`) y Tekla Structures (`.db1`):
//! qué son y lo que se puede decir de ellos sin el programa. Visto en archivos de ejemplo públicos (ver
//! `docs/modelos-estructurales.md`):
//!
//! - **CSI**: una cabecera de 48 bytes (tres textos ASCII de 16 bytes: el programa, «SAP2000», «ETABS 2015»; su
//!   versión, «17.0.0»; y su compilación) y, desde 2013 aprox., el largo de una **miniatura PNG** (4 bytes), la
//!   miniatura y el modelo **en gzip** (ETABS 2019+, con una tabla de 10 desplazamientos delante). De ahí sale la
//!   vista rápida de [`crate::csi_binario`]. Las versiones antiguas (SAP2000 15, ETABS 9) van sin comprimir y no se
//!   leen.
//! - **Robot** (`.rtd`): un almacenamiento compuesto de Microsoft ([`crate::cfb`]) con sus propiedades de resumen
//!   (título, autor, y en «Comentarios» la versión de Robot y cuántos nudos, barras y elementos finitos tiene) y
//!   unas tablas binarias propias (`RV6STR/NDCOR`, las coordenadas de los nudos…). Se da la ficha, no el 3D.
//! - **Tekla** (`.db1`): un gzip (de uno o varios miembros) que, descomprimido, empieza por `Xsteel`, el tipo de base
//!   (0x85 modelo, 0x80 registros, 0x20 dibujo), la versión de almacenamiento («9.08», Tekla 2021) y el GUID del
//!   modelo. Se da esa ficha (dato del estudio de formatos de Universal Editor, `docs/formatos/estructuras-binarios.md`,
//!   comprobado aquí solo con sintéticos: no hubo muestra).
//! - **CYPECAD**: sin muestras públicas que mirar; se dice qué contenedor es (ZIP, almacenamiento compuesto,
//!   SQLite, gzip o desconocido) y, si es un ZIP, qué archivos lleva.
//!
//! **Privacidad**: de las propiedades de resumen no se dan el autor, quién lo guardó ni la plantilla (nombres y
//! rutas de alguien); de los binarios de CSI nunca el equipo ni las rutas que guardan dentro.

/// Qué contenedor es un binario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contenedor {
    /// CSI con el modelo en gzip tras la miniatura (SAP2000, CSiBridge, SAFE, ETABS hasta 2018).
    CsiGzip,
    /// CSI de ETABS 2019+: una tabla de trozos y el gzip.
    CsiPorTrozos,
    /// CSI antiguo, sin comprimir.
    CsiSinComprimir,
    /// Almacenamiento compuesto de Microsoft (OLE).
    Ole,
    Zip,
    Gzip,
    Sqlite,
    /// Una base de Microsoft Access (p. ej. la exportación a Access de CSI, no el modelo).
    Access,
    /// RAR o 7z: un comprimido que hay que abrir en el ordenador.
    Comprimido,
    Desconocido,
}

impl Contenedor {
    /// Para decirlo (en español; la app lo dice en su idioma).
    pub fn texto(self) -> &'static str {
        match self {
            Contenedor::CsiGzip | Contenedor::CsiPorTrozos => "modelo de CSI comprimido",
            Contenedor::CsiSinComprimir => "modelo de CSI sin comprimir (versión antigua)",
            Contenedor::Ole => "almacenamiento compuesto de Microsoft (OLE)",
            Contenedor::Zip => "archivo ZIP",
            Contenedor::Gzip => "archivo gzip",
            Contenedor::Sqlite => "base de datos SQLite",
            Contenedor::Access => "base de datos de Microsoft Access",
            Contenedor::Comprimido => "archivo comprimido RAR o 7z",
            Contenedor::Desconocido => "formato binario propio",
        }
    }
}

/// Lo que se sabe de un binario.
#[derive(Debug, Clone, PartialEq)]
pub struct InfoBinario {
    /// «SAP2000», «ETABS 2015», «Robot Structural Analysis»…
    pub programa: String,
    pub version: String,
    pub compilacion: String,
    /// La miniatura PNG, si la trae.
    pub miniatura: Option<Vec<u8>>,
    /// Si el modelo va comprimido (los de CSI de 2013 en adelante).
    pub comprimido: bool,
    pub contenedor: Contenedor,
    /// Lo demás que se sabe, como (nombre en español, valor): título, autor, cuántos nudos…
    pub datos: Vec<(String, String)>,
}

impl InfoBinario {
    /// «SAP2000 17.0.0», «ETABS 22.5.1»: con la versión del programa (en CSI, de las dos de la cabecera, la de dos
    /// puntos; la otra es la de la base de datos: ETABS pone primero «22.50» y luego «22.5.1»).
    pub fn texto(&self) -> String {
        let puntos = |v: &str| v.matches('.').count();
        let v = if (puntos(&self.compilacion) == 2 && puntos(&self.version) != 2)
            || self.version.is_empty()
        {
            &self.compilacion
        } else {
            &self.version
        };
        format!("{} {}", self.programa, v).trim().to_string()
    }

    fn de(programa: &str, contenedor: Contenedor) -> InfoBinario {
        InfoBinario {
            programa: programa.into(),
            version: String::new(),
            compilacion: String::new(),
            miniatura: None,
            comprimido: false,
            contenedor,
            datos: Vec::new(),
        }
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
    // Uno de los programas de CSI que se conocen, o cualquier nombre si la estructura cuadra: 48 bytes de texto y una
    // miniatura PNG en 0x34 (del estudio de Universal Editor: así entra un programa de CSI del que no hay muestra).
    let con_png = b.len() >= 60
        && b[..48].iter().all(|c| (0x20..0x7f).contains(c))
        && b[52..].starts_with(&[0x89, b'P', b'N', b'G']);
    if programa.is_empty() || !(PROGRAMAS.iter().any(|p| u.starts_with(p)) || con_png) {
        return None;
    }
    // Una «versión» sin cifras («..», la de SAFE 2016) no se dice.
    let con_cifras = |v: String| {
        if v.chars().any(|c| c.is_ascii_digit()) {
            v
        } else {
            String::new()
        }
    };
    let version = con_cifras(campo(1).unwrap_or_default());
    let compilacion = con_cifras(campo(2).unwrap_or_default());
    let mut miniatura = None;
    let mut comprimido = false;
    let mut contenedor = Contenedor::CsiSinComprimir;
    if b.len() >= 60 {
        let n = u32::from_le_bytes([b[48], b[49], b[50], b[51]]) as usize;
        let png = &b[52..];
        // Como mucho 1 MB (la de los programas es de 120 × 120).
        if n >= 8
            && n <= png.len()
            && n <= 1 << 20
            && png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
        {
            miniatura = Some(png[..n].to_vec());
            let resto = &png[n..];
            comprimido = resto.starts_with(&[0x1F, 0x8B]);
            if comprimido {
                contenedor = Contenedor::CsiGzip;
            }
        }
        if let Some(g) = crate::csi_binario::inicio_del_gzip(b)
            && !comprimido
        {
            comprimido = true;
            contenedor = if g > 52 + miniatura.as_ref().map_or(0, |m| m.len()) {
                Contenedor::CsiPorTrozos
            } else {
                Contenedor::CsiGzip
            };
        }
    }
    Some(InfoBinario {
        programa,
        version,
        compilacion,
        miniatura,
        comprimido,
        contenedor,
        datos: Vec::new(),
    })
}

/// **Qué es un binario**, mirando sus bytes (y su extensión, para decir de qué programa es lo que no se reconoce
/// por dentro). `None` si no parece un modelo binario.
pub fn examinar(b: &[u8], ext: &str) -> Option<InfoBinario> {
    if let Some(i) = identificar(b) {
        return Some(i);
    }
    let ext = ext.to_ascii_lowercase();
    if crate::cfb::es(b) {
        let c = crate::cfb::Cfb::abrir(b);
        let es_robot = ext == "rtd"
            || c.as_ref()
                .is_some_and(|c| c.entradas.iter().any(|e| e.ruta.starts_with("/RV6STR")));
        let mut i = InfoBinario::de(
            if es_robot {
                "Robot Structural Analysis"
            } else {
                programa_por_extension(&ext)
            },
            Contenedor::Ole,
        );
        if let Some(c) = c {
            robot(&c, &mut i);
        }
        return (es_robot || es_extension_binaria(&ext)).then_some(i);
    }
    if !es_extension_binaria(&ext) {
        return None;
    }
    let mut i = InfoBinario::de(programa_por_extension(&ext), Contenedor::Desconocido);
    let contenido = |i: &mut InfoBinario, v: Vec<String>| {
        if !v.is_empty() {
            let mas = if v.len() > 40 {
                format!("\n(+{})", v.len() - 40)
            } else {
                String::new()
            };
            i.datos.push((
                "Contenido".into(),
                format!("{}{mas}", v[..v.len().min(40)].join("\n")),
            ));
        }
    };
    if b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06") {
        i.contenedor = Contenedor::Zip;
        let mut v = nombres_del_zip_central(b, 2000);
        if v.is_empty() {
            v = nombres_del_zip(b, 40);
        }
        contenido(&mut i, v);
    } else if b.starts_with(&[0x1F, 0x8B]) {
        i.contenedor = Contenedor::Gzip;
        tekla(b, &mut i);
    } else if b.starts_with(b"SQLite format 3\0") {
        i.contenedor = Contenedor::Sqlite;
        contenido(&mut i, tablas_de_sqlite(b));
    } else if b.len() > 20 && (&b[4..19] == b"Standard Jet DB" || &b[4..19] == b"Standard ACE DB") {
        i.contenedor = Contenedor::Access;
        i.datos.push((
            "Nota".into(),
            "Es una base de datos de Access (como la exportación a Access de CSI), no el modelo"
                .into(),
        ));
    } else if b.starts_with(b"Rar!\x1a\x07") || b.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C])
    {
        i.contenedor = Contenedor::Comprimido;
        i.datos.push((
            "Nota".into(),
            "Es un comprimido RAR o 7z: descomprímelo en el ordenador".into(),
        ));
    } else if ext == "fdb" || ext == "fbk" {
        // `.fdb` es también la extensión de las bases Firebird.
        i.datos.push((
            "Nota".into(),
            "No es un modelo de SAFE reconocible (¿una base de datos Firebird?)".into(),
        ));
    }
    Some(i)
}

/// La ficha de una base de Tekla (`Xsteel` al principio de lo descomprimido).
fn tekla(b: &[u8], i: &mut InfoBinario) {
    let mut cabeza = Vec::new();
    let _ = crate::inflar::gzip(b, 16 << 20, &mut |t| {
        cabeza.extend_from_slice(&t[..t.len().min(64)]);
        false
    });
    if cabeza.starts_with(b"DBV@") {
        i.programa = "Tekla Structures".into();
        i.datos.push((
            "Nota".into(),
            "Es una base de entorno u opciones de Tekla, no el modelo".into(),
        ));
        return;
    }
    if cabeza.len() < 12 || !cabeza.starts_with(b"Xsteel") {
        return;
    }
    i.programa = "Tekla Structures".into();
    let tipo = match cabeza[6] {
        0x85 => "base del modelo",
        0x80 => "registros del modelo",
        0x20 => "dibujo",
        _ => "",
    };
    if !tipo.is_empty() {
        i.datos.push(("Tipo".into(), tipo.into()));
    }
    let v = String::from_utf8_lossy(&cabeza[8..12]).trim().to_string();
    if v.chars().all(|c| c.is_ascii_digit() || c == '.') && !v.is_empty() {
        // La versión de almacenamiento y el año de Tekla que la usa (según el estudio citado arriba).
        let anyo = match v.as_str() {
            "9.08" => " (Tekla 2021)",
            "9.21" => " (Tekla 2022)",
            "9.52" => " (Tekla 2024)",
            "9.60" => " (Tekla 2025)",
            "9.65" | "9.66" => " (Tekla 2026)",
            _ => "",
        };
        i.version = v.clone();
        i.datos
            .push(("Versión de almacenamiento".into(), format!("{v}{anyo}")));
    }
}

/// La ficha de un `.rtd`: sus propiedades de resumen y lo que dice su comentario, y cuántos nudos tiene.
fn robot(c: &crate::cfb::Cfb, i: &mut InfoBinario) {
    for (k, v) in crate::cfb::resumen(c) {
        if k == "Comentarios" {
            // «File created (version): 31.0.2.6200 · Nodes: 980 · Bars, panels and objects: 26…», uno por renglón.
            for l in v.lines() {
                let Some((a, b)) = l.split_once(':') else {
                    continue;
                };
                let (a, b) = (a.trim(), b.trim());
                let nombre = match a.to_ascii_lowercase().as_str() {
                    "file created (version)" => "Creado con la versión",
                    "file modified (version)" => {
                        i.version = b.to_string();
                        // La versión interna y su año (31 → 2018…), la numeración habitual de Autodesk.
                        if let Some(a) = b
                            .split('.')
                            .next()
                            .and_then(|x| x.parse::<u32>().ok())
                            .filter(|x| (25..=45).contains(x))
                        {
                            i.datos.push(("Robot".into(), format!("≈ {}", a + 1987)));
                        }
                        "Guardado con la versión"
                    }
                    "structure type" => "Tipo de estructura",
                    "nodes" => "Nudos",
                    "bars, panels and objects" => "Barras, paneles y objetos",
                    "bar fes" => "Elementos finitos de barra",
                    "surface fes" => "Elementos finitos de superficie",
                    "solid fes" => "Elementos finitos sólidos",
                    _ => continue,
                };
                if !b.is_empty() {
                    i.datos.push((nombre.into(), b.into()));
                }
            }
        } else if (k == "Título" || k == "Asunto" || k == "Palabras clave")
            && !v.contains('\\')
            && !v.contains(":/")
        {
            // El autor, quién lo guardó y la plantilla, no: son nombres y rutas de alguien.
            i.datos.push((k, v));
        }
    }
    // Las coordenadas de los nudos (una tabla binaria: cabecera de 32 bytes, luego x, y, z de 8 bytes cada uno).
    if let Some(d) = c.leer("/RV6STR/NDCOR", 64 * 1024 * 1024)
        && d.len() >= 32
        && u16::from_le_bytes([d[0], d[1]]) == 0x32
        && u16::from_le_bytes([d[2], d[3]]) == 24
    {
        let cab = u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize;
        let n = u32::from_le_bytes([d[8], d[9], d[10], d[11]]) as usize;
        if (16..=256).contains(&cab) && cab + 24 * n <= d.len() && n > 0 {
            let mut lo = [f64::MAX; 3];
            let mut hi = [f64::MIN; 3];
            for k in 0..n {
                for e in 0..3 {
                    let o = cab + 24 * k + 8 * e;
                    let x = f64::from_le_bytes(d[o..o + 8].try_into().unwrap_or([0; 8]));
                    if x.is_finite() {
                        lo[e] = lo[e].min(x);
                        hi[e] = hi[e].max(x);
                    }
                }
            }
            if lo.iter().zip(&hi).all(|(a, b)| a <= b) {
                let c = crate::texto::corto;
                i.datos.push((
                    "Extensión del modelo".into(),
                    format!(
                        "{} × {} × {}",
                        c(hi[0] - lo[0]),
                        c(hi[1] - lo[1]),
                        c(hi[2] - lo[2])
                    ),
                ));
            }
        }
    }
}

/// Los nombres de los archivos de un ZIP por su directorio central (el fin del directorio, en los últimos 70 KB).
fn nombres_del_zip_central(b: &[u8], max: usize) -> Vec<String> {
    let mut v = Vec::new();
    let desde = b.len().saturating_sub(70_000 + 22);
    let Some(e) = (desde..b.len().saturating_sub(21))
        .rev()
        .find(|&i| b[i..].starts_with(b"PK\x05\x06"))
    else {
        return v;
    };
    let n = u16::from_le_bytes([b[e + 10], b[e + 11]]) as usize;
    let mut p = u32::from_le_bytes([b[e + 16], b[e + 17], b[e + 18], b[e + 19]]) as usize;
    for _ in 0..n.min(max) {
        if p + 46 > b.len() || !b[p..].starts_with(b"PK\x01\x02") {
            break;
        }
        let le16 = |o: usize| u16::from_le_bytes([b[p + o], b[p + o + 1]]) as usize;
        let (nl, el, cl) = (le16(28), le16(30), le16(32));
        if let Some(nm) = b.get(p + 46..p + 46 + nl) {
            v.push(String::from_utf8_lossy(nm).into_owned());
        }
        p += 46 + nl + el + cl;
    }
    v
}

/// Un entero de largo variable de SQLite (big-endian, 7 bits por byte, el noveno entero).
fn varint(b: &[u8], mut p: usize) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for k in 0..9 {
        let c = *b.get(p)?;
        p += 1;
        if k == 8 {
            return Some(((v << 8) | c as u64, p));
        }
        v = (v << 7) | (c & 0x7F) as u64;
        if c & 0x80 == 0 {
            return Some((v, p));
        }
    }
    Some((v, p))
}

/// Los nombres de las tablas de una base SQLite (las de `sqlite_master`, si caben en su primera página).
fn tablas_de_sqlite(b: &[u8]) -> Vec<String> {
    let mut v = Vec::new();
    if b.len() < 200 || b[100] != 0x0D {
        return v;
    }
    let celdas = u16::from_be_bytes([b[103], b[104]]) as usize;
    for k in 0..celdas.min(500) {
        let Some(ptr) = b
            .get(108 + 2 * k..110 + 2 * k)
            .map(|x| u16::from_be_bytes([x[0], x[1]]) as usize)
        else {
            break;
        };
        let Some((_, p)) = varint(b, ptr) else {
            continue;
        };
        let Some((_, p)) = varint(b, p) else { continue };
        let Some((hl, mut q)) = varint(b, p) else {
            continue;
        };
        let fin = p.saturating_add(hl as usize);
        let mut tipos = Vec::new();
        while q < fin && tipos.len() < 8 {
            let Some((t, nq)) = varint(b, q) else { break };
            tipos.push(t);
            q = nq;
        }
        let mut o = fin;
        let mut valores = Vec::new();
        for t in tipos.iter().take(2) {
            let largo = match *t {
                0 | 8 | 9 => 0,
                1..=4 => *t as usize,
                5 => 6,
                6 | 7 => 8,
                n if n >= 12 => ((n - 12) / 2) as usize,
                _ => 0,
            };
            valores.push(
                b.get(o..o + largo)
                    .map(|x| String::from_utf8_lossy(x).into_owned())
                    .unwrap_or_default(),
            );
            o += largo;
        }
        if valores.len() == 2 && valores[0] == "table" {
            v.push(valores[1].clone());
        }
    }
    v
}

/// Los nombres de los primeros archivos de un ZIP (por sus cabeceras locales).
fn nombres_del_zip(b: &[u8], max: usize) -> Vec<String> {
    let mut v = Vec::new();
    let mut p = 0;
    while p + 30 <= b.len() && b[p..].starts_with(b"PK\x03\x04") && v.len() < max {
        let le16 = |o: usize| u16::from_le_bytes([b[p + o], b[p + o + 1]]) as usize;
        let le32 = |o: usize| {
            u32::from_le_bytes([b[p + o], b[p + o + 1], b[p + o + 2], b[p + o + 3]]) as usize
        };
        let (flags, comp, n, extra) = (le16(6), le32(18), le16(26), le16(28));
        let Some(nombre) = b.get(p + 30..p + 30 + n) else {
            break;
        };
        v.push(String::from_utf8_lossy(nombre).into_owned());
        if flags & 8 != 0 {
            // El tamaño va detrás de los datos: no se sigue.
            break;
        }
        p += 30 + n + extra + comp;
    }
    v
}

/// **Las copias de texto** que el programa de un binario de CSI guarda solas al lado, en cada guardado, y las que se
/// exportan a mano (por orden de preferencia): `.$et`/`.e2k` de un `.edb`, `.$2k`/`.s2k` de un `.sdb`, `.$sf`/`.f2k`
/// de un `.fdb`, `.$br`/`.b2k` de un `.bdb` (y lo mismo de sus copias `.ebk`, `.sbk`, `.fbk`, `.bbk`).
pub fn copias_de_texto(ext: &str) -> &'static [&'static str] {
    match ext.to_ascii_lowercase().as_str() {
        "edb" | "ebk" => &["$et", "e2k"],
        "sdb" | "sbk" => &["$2k", "s2k"],
        "fdb" | "fbk" => &["$sf", "f2k"],
        "bdb" | "bbk" => &["$br", "b2k"],
        _ => &[],
    }
}

/// Las extensiones de los binarios (de CSI, Robot, CYPECAD y Tekla).
pub fn es_extension_binaria(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "sdb"
            | "edb"
            | "fdb"
            | "bdb"
            | "sbk"
            | "ebk"
            | "fbk"
            | "bbk"
            | "rtd"
            | "c3e"
            | "cyp"
            | "db1"
    )
}

/// El programa de un binario por su extensión.
pub fn programa_por_extension(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "edb" | "ebk" => "ETABS",
        "fdb" | "fbk" => "SAFE",
        "bdb" | "bbk" => "CSiBridge",
        "rtd" => "Robot Structural Analysis",
        "c3e" | "cyp" => "CYPECAD",
        "db1" => "Tekla Structures",
        _ => "SAP2000",
    }
}

/// **Cómo exportarlo a texto**, en español (la app lo dice en su idioma).
pub fn como_exportar(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "edb" | "ebk" => {
            "En ETABS: Archivo › Exportar › Archivo de texto ETABS .e2k, y abre ese .e2k"
        }
        "fdb" | "fbk" => {
            "En SAFE: Archivo › Exportar › Archivo de texto SAFE .f2k, y abre ese .f2k"
        }
        "bdb" | "bbk" => {
            "En CSiBridge: Archivo › Exportar › Archivo de texto .b2k, y abre ese .b2k"
        }
        "rtd" => "En Robot: Archivo › Guardar como › archivo de texto .str, y abre ese .str",
        "c3e" | "cyp" => {
            "En CYPECAD: exporta la obra a IFC (Archivo › Exportar › IFC) y abre ese .ifc"
        }
        "db1" => "En Tekla Structures: Archivo › Exportar › IFC, y abre ese .ifc",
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
        assert_eq!(i.contenedor, Contenedor::CsiGzip);
    }

    #[test]
    fn una_antigua_y_lo_que_no_es() {
        let mut b = cabecera("ETABS", "9.60", "9.6.0");
        b.extend([9, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let i = identificar(&b).unwrap();
        assert_eq!(i.programa, "ETABS");
        assert!(i.miniatura.is_none() && !i.comprimido);
        assert_eq!(i.contenedor, Contenedor::CsiSinComprimir);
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

    #[test]
    fn el_contenedor_de_lo_demas() {
        let mut zip = b"PK\x03\x04".to_vec();
        zip.extend([
            20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 3, 0, 0, 0, 7, 0, 0, 0,
        ]);
        zip.extend(b"obra.c3");
        zip.extend(b"abc");
        let i = examinar(&zip, "cyp").unwrap();
        assert_eq!(
            (i.programa.as_str(), i.contenedor),
            ("CYPECAD", Contenedor::Zip)
        );
        assert_eq!(i.datos[0].1, "obra.c3");
        let i = examinar(b"SQLite format 3\0........", "db1").unwrap();
        assert_eq!(
            (i.programa.as_str(), i.contenedor),
            ("Tekla Structures", Contenedor::Sqlite)
        );
        assert_eq!(
            examinar(&[1, 2, 3], "c3e").unwrap().contenedor,
            Contenedor::Desconocido
        );
        // Un .fdb que no es de SAFE: quizá una base Firebird. Access y RAR, dichos.
        assert!(
            examinar(&[1, 0, 0, 0, 0x80, 0, 0, 0, 9, 9], "fdb")
                .unwrap()
                .datos[0]
                .1
                .contains("Firebird")
        );
        let mut acc = vec![0u8, 1, 0, 0];
        acc.extend(b"Standard Jet DB\0\0\0\0\0");
        assert_eq!(
            examinar(&acc, "cyp").unwrap().contenedor,
            Contenedor::Access
        );
        assert_eq!(
            examinar(b"Rar!\x1a\x07\x00 datos", "cyp")
                .unwrap()
                .contenedor,
            Contenedor::Comprimido
        );
        // Una cabecera de CSI de un programa que no se conoce, pero con su miniatura: se acepta; sin ella, no.
        let mut otro = cabecera("CSI Futuro", "11.0.0", "11.00");
        otro.extend(12u32.to_le_bytes());
        otro.extend([0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4]);
        assert_eq!(identificar(&otro).unwrap().programa, "CSI Futuro");
        let mut nadie = cabecera("Lo que sea", "1", "2");
        nadie.extend([0u8; 20]);
        assert!(identificar(&nadie).is_none());
        assert_eq!(copias_de_texto("EBK"), ["$et", "e2k"]);
        // Una base de Tekla inventada: gzip con «Xsteel», el tipo, la versión y un GUID.
        let mut x = b"Xsteel\x85 9.08 ".to_vec();
        x.extend(b"00000000-0000-4000-8000-000000000001");
        x.extend([0u8; 100]);
        let i = examinar(&crate::inflar::gzip_guardado(&x), "db1").unwrap();
        assert_eq!(i.programa, "Tekla Structures");
        assert!(
            i.datos.contains(&(
                "Versión de almacenamiento".into(),
                "9.08 (Tekla 2021)".into()
            )),
            "{:?}",
            i.datos
        );
        assert!(i.datos.contains(&("Tipo".into(), "base del modelo".into())));
        assert!(examinar(&[1, 2, 3], "txt").is_none());
        // Un .rtd inventado: sus propiedades de resumen y sus nudos.
        let mut nd = Vec::new();
        nd.extend(0x32u16.to_le_bytes());
        nd.extend(24u16.to_le_bytes());
        nd.extend(32u32.to_le_bytes());
        nd.extend(2u32.to_le_bytes());
        nd.resize(32, 0);
        for x in [0.0f64, 0.0, 0.0, 12.0, 8.0, 6.0] {
            nd.extend(x.to_le_bytes());
        }
        let f = crate::cfb::sintetico::hacer(&[
            (
                "\u{5}SummaryInformation",
                crate::cfb::sintetico::resumen(&[
                    (2, "Nave inventada"),
                    (4, "Alguien"),
                    (
                        6,
                        "File modified (version): 35.0.1\r\nNodes: 2\r\nStructure type: Frame 3D",
                    ),
                ]),
            ),
            ("RV6STR", Vec::new()),
            ("NDCOR", nd),
        ]);
        let i = examinar(&f, "rtd").unwrap();
        assert_eq!(i.programa, "Robot Structural Analysis");
        assert_eq!(i.version, "35.0.1");
        assert!(
            i.datos
                .contains(&("Título".into(), "Nave inventada".into())),
            "{:?}",
            i.datos
        );
        assert!(i.datos.contains(&("Nudos".into(), "2".into())));
        assert!(i.datos.contains(&("Robot".into(), "≈ 2022".into())));
        // El autor no se enseña.
        assert!(!i.datos.iter().any(|(_, v)| v == "Alguien"));
    }
}
