//! Un Revit sintetico para las pruebas (de esta libreria y de la FFI): un
//! escritor CFB minimo (version 3) y un archivo con la forma de un Revit 2024.
//! No es un archivo real; solo tiene los flujos que se leen.

use crate::{cfb, vista_previa};

// ---------------------------------------------------------------- escritor

const FIN: u32 = 0xFFFF_FFFE;
const LIBRE: u32 = 0xFFFF_FFFF;
const FATSECT: u32 = 0xFFFF_FFFD;

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
}

/// Un CFB version 3 (sectores de 512) con los flujos dados (rutas con `/`).
pub fn construir_cfb(flujos: &[(&str, Vec<u8>)]) -> Vec<u8> {
    // Directorio: raiz, almacenes y flujos.
    struct E {
        nombre: String,
        tipo: u8,
        hijos: Vec<usize>,
        datos: Vec<u8>,
        inicio: u32,
    }
    let mut ents = vec![E {
        nombre: "Root Entry".into(),
        tipo: 5,
        hijos: vec![],
        datos: vec![],
        inicio: FIN,
    }];
    for (ruta, datos) in flujos {
        let mut padre = 0usize;
        let partes: Vec<&str> = ruta.split('/').collect();
        for (k, parte) in partes.iter().enumerate() {
            let ultimo = k + 1 == partes.len();
            let existente = ents[padre]
                .hijos
                .iter()
                .copied()
                .find(|&h| ents[h].nombre == *parte);
            padre = match existente {
                Some(h) => h,
                None => {
                    ents.push(E {
                        nombre: parte.to_string(),
                        tipo: if ultimo { 2 } else { 1 },
                        hijos: vec![],
                        datos: if ultimo { datos.clone() } else { vec![] },
                        inicio: FIN,
                    });
                    let i = ents.len() - 1;
                    ents[padre].hijos.push(i);
                    i
                }
            };
        }
    }
    // Mini flujo y sectores normales.
    let mut mini: Vec<u8> = Vec::new();
    let mut mini_fat: Vec<u32> = Vec::new();
    let mut sectores: Vec<Vec<u8>> = Vec::new();
    let mut fat: Vec<u32> = Vec::new();
    let poner_cadena = |datos: &[u8], sectores: &mut Vec<Vec<u8>>, fat: &mut Vec<u32>| -> u32 {
        if datos.is_empty() {
            return FIN;
        }
        let ini = sectores.len() as u32;
        let n = datos.len().div_ceil(512);
        for k in 0..n {
            let mut s = datos[k * 512..((k + 1) * 512).min(datos.len())].to_vec();
            s.resize(512, 0);
            sectores.push(s);
            fat.push(if k + 1 == n { FIN } else { ini + k as u32 + 1 });
        }
        ini
    };
    for e in ents.iter_mut().skip(1) {
        if e.tipo != 2 || e.datos.is_empty() {
            continue;
        }
        if e.datos.len() < 4096 {
            let ini = (mini.len() / 64) as u32;
            let n = e.datos.len().div_ceil(64);
            for k in 0..n {
                mini_fat.push(if k + 1 == n { FIN } else { ini + k as u32 + 1 });
            }
            mini.extend_from_slice(&e.datos);
            mini.resize(mini.len().div_ceil(64) * 64, 0);
            e.inicio = ini;
        } else {
            e.inicio = poner_cadena(&e.datos, &mut sectores, &mut fat);
        }
    }
    let tam_mini = mini.len() as u64;
    ents[0].inicio = poner_cadena(&mini, &mut sectores, &mut fat);
    let mf_bytes: Vec<u8> = mini_fat.iter().flat_map(|x| x.to_le_bytes()).collect();
    let primer_mini_fat = poner_cadena(&mf_bytes, &mut sectores, &mut fat);
    let n_mini_fat = mf_bytes.len().div_ceil(512) as u32;
    // Directorio (hermanos encadenados por la derecha).
    let mut dir = Vec::new();
    for (i, e) in ents.iter().enumerate() {
        let mut d = vec![0u8; 128];
        let n = utf16(&e.nombre);
        d[..n.len()].copy_from_slice(&n);
        d[64..66].copy_from_slice(&((n.len() + 2) as u16).to_le_bytes());
        d[66] = e.tipo;
        d[67] = 1;
        // Hermano derecho: el siguiente hijo del mismo padre.
        let der = ents
            .iter()
            .find_map(|p| {
                let k = p.hijos.iter().position(|&h| h == i)?;
                Some(p.hijos.get(k + 1).map_or(LIBRE, |&h| h as u32))
            })
            .unwrap_or(LIBRE);
        d[68..72].copy_from_slice(&LIBRE.to_le_bytes());
        d[72..76].copy_from_slice(&der.to_le_bytes());
        let hijo = e.hijos.first().map_or(LIBRE, |&h| h as u32);
        d[76..80].copy_from_slice(&hijo.to_le_bytes());
        d[116..120].copy_from_slice(&e.inicio.to_le_bytes());
        let tam = if i == 0 {
            tam_mini
        } else {
            e.datos.len() as u64
        };
        d[120..128].copy_from_slice(&tam.to_le_bytes());
        dir.extend(d);
    }
    let primer_dir = poner_cadena(&dir, &mut sectores, &mut fat);
    // La FAT al final (un sector alcanza para 128 sectores; se agregan los que hagan falta).
    let mut n_fat = 1usize;
    while (sectores.len() + n_fat) > n_fat * 128 {
        n_fat += 1;
    }
    assert!(n_fat <= 109);
    let ini_fat = sectores.len() as u32;
    fat.extend(std::iter::repeat_n(FATSECT, n_fat));
    fat.resize(n_fat * 128, LIBRE);
    let mut cab = vec![0u8; 512];
    cab[..8].copy_from_slice(&cfb::FIRMA);
    cab[24..26].copy_from_slice(&0x3Eu16.to_le_bytes());
    cab[26..28].copy_from_slice(&3u16.to_le_bytes());
    cab[28..30].copy_from_slice(&0xFFFEu16.to_le_bytes());
    cab[30..32].copy_from_slice(&9u16.to_le_bytes());
    cab[32..34].copy_from_slice(&6u16.to_le_bytes());
    cab[44..48].copy_from_slice(&(n_fat as u32).to_le_bytes());
    cab[48..52].copy_from_slice(&primer_dir.to_le_bytes());
    cab[56..60].copy_from_slice(&4096u32.to_le_bytes());
    cab[60..64].copy_from_slice(&primer_mini_fat.to_le_bytes());
    cab[64..68].copy_from_slice(&n_mini_fat.to_le_bytes());
    cab[68..72].copy_from_slice(&FIN.to_le_bytes());
    for k in 0..109 {
        let v = if k < n_fat { ini_fat + k as u32 } else { LIBRE };
        cab[76 + 4 * k..80 + 4 * k].copy_from_slice(&v.to_le_bytes());
    }
    let mut out = cab;
    for s in sectores {
        out.extend(s);
    }
    for c in fat.chunks(128) {
        out.extend(c.iter().flat_map(|x| x.to_le_bytes()));
    }
    out
}

pub fn gzip(datos: &[u8]) -> Vec<u8> {
    let mut v = vec![0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0, 0, 0xFF];
    v.extend(miniz_oxide::deflate::compress_to_vec(datos, 6));
    v
}

fn png_minimo() -> Vec<u8> {
    let mut p = vision_previa_firma();
    let chunk = |tipo: &[u8], datos: &[u8]| {
        let mut c = (datos.len() as u32).to_be_bytes().to_vec();
        c.extend(tipo);
        c.extend(datos);
        c.extend([0u8; 4]); // CRC: no se comprueba
        c
    };
    let mut ihdr = 16u32.to_be_bytes().to_vec();
    ihdr.extend(9u32.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    p.extend(chunk(b"IHDR", &ihdr));
    p.extend(chunk(b"IDAT", &[1, 2, 3]));
    p.extend(chunk(b"IEND", &[]));
    p
}

fn vision_previa_firma() -> Vec<u8> {
    vista_previa::FIRMA_PNG.to_vec()
}

/// Un Revit 2024 sintetico (no es un archivo real: tiene la forma).
/// Las palabras de tipo del esquema.
mod t {
    pub fn u64() -> Vec<u8> {
        vec![0x0b, 0, 0, 0]
    }
    pub fn f64() -> Vec<u8> {
        vec![7, 0, 0, 0]
    }
    pub fn cadena() -> Vec<u8> {
        vec![8, 0x60, 0, 0]
    }
    pub fn clase() -> Vec<u8> {
        vec![0x0a, 0, 0, 0]
    }
    pub fn valor(tag: u16) -> Vec<u8> {
        let mut v = vec![0x0e, 0, 0, 0];
        v.extend(tag.to_le_bytes());
        v
    }
    pub fn puntero() -> Vec<u8> {
        vec![0x0e, 0x01, 0, 0]
    }
    pub fn debil() -> Vec<u8> {
        vec![0x0e, 0x03, 0, 0]
    }
    pub fn mapa_punteros() -> Vec<u8> {
        vec![0x0e, 0x51, 0, 0]
    }
    pub fn mapa_valores(tag: u16) -> Vec<u8> {
        let mut v = vec![0x0e, 0x50, 0, 0];
        v.extend(tag.to_le_bytes());
        v
    }
    pub fn vec_f64(n: u32) -> Vec<u8> {
        let mut v = vec![7, 0x10, 0, 0];
        v.extend(n.to_le_bytes());
        v
    }
    pub fn vec_valores(n: u32, tag: u16) -> Vec<u8> {
        let mut v = vec![0x0e, 0x10, 0, 0];
        v.extend(n.to_le_bytes());
        v.extend(tag.to_le_bytes());
        v
    }
    pub fn vec_debiles(n: u32) -> Vec<u8> {
        let mut v = vec![0x0e, 0x13, 0, 0];
        v.extend(n.to_le_bytes());
        v
    }
    /// `[cont<[f64; m]>; n]`.
    pub fn matriz(n: u32, m: u32) -> Vec<u8> {
        let mut v = vec![0x0d, 0x10, 0, 0];
        v.extend(n.to_le_bytes());
        v.extend([1, 0, 0, 0, 0x20]);
        v.extend(vec_f64(m));
        v
    }
}

/// Una clase del esquema sintetico: nombre, base y campos (nombre y tipo).
type ClaseSintetica<'a> = (&'a str, u16, Vec<(&'a str, Vec<u8>)>);

/// Un esquema: clases en orden (etiquetas desde 12), con su base y campos.
fn esquema_de(clases: &[ClaseSintetica<'_>]) -> Vec<u8> {
    let mut e = Vec::new();
    for (nombre, base, campos) in clases {
        e.extend(0u16.to_le_bytes());
        e.extend((nombre.len() as u16).to_le_bytes());
        e.extend(nombre.as_bytes());
        e.extend(base.to_le_bytes());
        e.extend(1u32.to_le_bytes());
        e.extend((campos.len() as u32).to_le_bytes());
        for (n, tipo) in campos {
            e.extend((n.len() as u32).to_le_bytes());
            e.extend(n.as_bytes());
            e.extend(tipo);
        }
        e.extend(0u32.to_le_bytes());
    }
    e.extend([0u8; 4]);
    e
}

/// Un objeto en construccion (little-endian).
#[derive(Default)]
struct Obj(Vec<u8>);
impl Obj {
    fn u16(mut self, x: u16) -> Self {
        self.0.extend(x.to_le_bytes());
        self
    }
    fn u32(mut self, x: u32) -> Self {
        self.0.extend(x.to_le_bytes());
        self
    }
    fn id(mut self, x: i64) -> Self {
        self.0.extend(x.to_le_bytes());
        self
    }
    fn f(mut self, xs: &[f64]) -> Self {
        for x in xs {
            self.0.extend(x.to_le_bytes());
        }
        self
    }
    fn cadena(mut self, s: &str) -> Self {
        let u: Vec<u16> = s.encode_utf16().collect();
        self.0.extend((u.len() as u32).to_le_bytes());
        for c in u {
            self.0.extend(c.to_le_bytes());
        }
        self
    }
    /// Un puntero a un objeto nuevo (`marca` 0xFFFFFFFF o su numero compartido).
    fn nuevo(self, marca: u32, tag: u16) -> Self {
        self.u32(marca).u16(tag)
    }
}

fn registro(id: u64, suma: Option<u32>, objeto: &[u8]) -> Vec<u8> {
    let mut v = id.to_le_bytes().to_vec();
    if let Some(s) = suma {
        v.extend(s.to_le_bytes());
    }
    v.extend((objeto.len() as u32).to_le_bytes());
    v.extend(objeto);
    v.extend((objeto.len() as u32).to_le_bytes());
    v
}

/// Un proyecto sintetico de Revit 2024 con grafo de objetos: un nivel
/// («Nivel 1», a 10 pies) y un muro (id 200, `OST_Walls`) en ese nivel, con
/// un parametro (`-1001300` = 3,5) y una cara cuadrada de 4 × 4 pies en su
/// `GElement`. Sirve para las pruebas de punta a punta del grafo, el
/// modelo, la geometria, el IFC y la API en C.
pub fn modelo_sintetico() -> Vec<u8> {
    // Etiquetas: el orden de definicion desde 12.
    const IDENT: u16 = 12;
    const EID: u16 = 13;
    const OUTLINE: u16 = 14;
    const CLASSDEF: u16 = 15;
    const HEADER: u16 = 16;
    const ELEMENT: u16 = 17;
    const LEVEL: u16 = 18;
    const PLANE: u16 = 19;
    const PVSD: u16 = 20;
    const PVD: u16 = 21;
    const SWALL: u16 = 22;
    const GELEMENT: u16 = 23;
    const GEOMETRY: u16 = 24;
    const FACE: u16 = 25;
    const LOOP: u16 = 26;
    const EDGE: u16 = 27;
    const EDGEPNT: u16 = 28;
    let clases = vec![
        ("Identifier", 0, vec![("m_id64", t::u64())]),
        ("ElementId", 0, vec![("m_id", t::valor(IDENT))]),
        ("Outline", 0, vec![("m_minmax", t::matriz(2, 3))]),
        ("ClassDefinitionRef", 0, vec![("m_ref", t::clase())]),
        (
            "ElementHeader",
            0,
            vec![
                ("m_categroryId", t::valor(EID)),
                ("m_classDef", t::valor(CLASSDEF)),
                ("m_pBBox", t::puntero()),
            ],
        ),
        (
            "Element",
            0,
            vec![
                ("m_pParamValueSetDouble", t::puntero()),
                ("m_id", t::valor(EID)),
                ("m_assocLevelId", t::valor(EID)),
                ("m_createdPhaseId", t::valor(EID)),
            ],
        ),
        (
            "Level",
            ELEMENT,
            vec![("m_text", t::cadena()), ("m_pSurface", t::puntero())],
        ),
        (
            "Plane",
            0,
            vec![
                ("m_origin", t::vec_f64(3)),
                ("m_xVec", t::vec_f64(3)),
                ("m_yVec", t::vec_f64(3)),
            ],
        ),
        (
            "ParamValueSetDouble",
            0,
            vec![("m_paramSet", t::mapa_valores(PVD))],
        ),
        (
            "ParamValueDouble",
            0,
            vec![("m_value", t::f64()), ("m_paramId", t::valor(EID))],
        ),
        ("SWall", ELEMENT, vec![]),
        (
            "GElement",
            0,
            vec![
                ("m_subNodes", t::mapa_punteros()),
                ("m_bBox", t::matriz(2, 3)),
            ],
        ),
        (
            "Geometry",
            0,
            vec![
                ("m_pFaces", t::mapa_punteros()),
                ("m_pEdges", t::mapa_punteros()),
            ],
        ),
        (
            "Face",
            0,
            vec![("m_pSurf", t::puntero()), ("m_pFirstLoop", t::puntero())],
        ),
        (
            "EdgeLoop",
            0,
            vec![("m_nextLoop", t::puntero()), ("m_next", t::debil())],
        ),
        (
            "Edge",
            0,
            vec![
                ("m_pFace", t::vec_debiles(2)),
                ("m_next", t::vec_debiles(2)),
                ("m_firstAndLastEdgePnts", t::vec_valores(2, EDGEPNT)),
            ],
        ),
        ("EdgePnt", 0, vec![("uv", t::matriz(2, 2))]),
    ];
    let formatos = gzip(&esquema_de(&clases));

    let cabecera = |cat: i64, clase: u16, caja: [f64; 6]| {
        Obj::default()
            .u16(HEADER)
            .id(cat)
            .u16(clase)
            .nuevo(u32::MAX, OUTLINE)
            .f(&caja)
            .0
    };
    let mut part = Vec::new();
    part.extend(registro(
        100,
        None,
        &cabecera(-2_000_240, LEVEL, [0.0, 0.0, 10.0, 0.0, 0.0, 10.0]),
    ));
    part.extend(registro(
        200,
        None,
        &cabecera(-2_000_011, SWALL, [0.0, 0.0, 0.0, 4.0, 4.0, 0.0]),
    ));
    part.extend([0xFFu8; 8]);
    part.extend([0u8; 8]);
    // Nivel: Element (sin parametros), su nombre y su plano.
    let nivel = Obj::default()
        .u16(LEVEL)
        .u32(0)
        .id(100)
        .id(-1)
        .id(-1)
        .cadena("Nivel 1")
        .nuevo(u32::MAX, PLANE)
        .f(&[0.0, 0.0, 10.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    part.extend(registro(100, Some(0x1234), &nivel.0));
    // Muro: un parametro de altura.
    let muro = Obj::default()
        .u16(SWALL)
        .nuevo(u32::MAX, PVSD)
        .id(200)
        .id(100)
        .id(3)
        .u32(1)
        .f(&[3.5])
        .id(-1_001_300);
    part.extend(registro(200, Some(0x5678), &muro.0));
    // GElement del muro: una cara cuadrada (u, v) de 0 a 4 en el plano z = 0.
    let esquinas = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
    let mut g = Obj::default()
        .u16(GELEMENT)
        .u32(1)
        .nuevo(u32::MAX, GEOMETRY)
        .f(&[0.0, 0.0, 0.0, 4.0, 4.0, 0.0])
        // Geometry: una cara (compartida, 3) y cuatro aristas (5 a 8).
        .u32(1)
        .nuevo(3, FACE)
        .u32(4)
        .nuevo(5, EDGE)
        .nuevo(6, EDGE)
        .nuevo(7, EDGE)
        .nuevo(8, EDGE)
        // Face 3: su plano y su lazo (compartido, 4).
        .nuevo(u32::MAX, PLANE)
        .nuevo(4, LOOP);
    for k in 0..4u32 {
        let siguiente = if k == 3 { 4 } else { 6 + k };
        let (a, b) = (esquinas[k as usize], esquinas[(k as usize + 1) % 4]);
        g = g
            .u32(3)
            .u32(0)
            .u32(siguiente)
            .u32(0)
            .f(&[a[0], a[1], 0.0, 0.0])
            .f(&[b[0], b[1], 0.0, 0.0]);
    }
    // El plano de la cara y el lazo (sin otro lazo; empieza en la arista 5).
    g = g
        .f(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0])
        .u32(0)
        .u32(5);
    part.extend(registro(200, Some(0x9abc), &g.0));
    let mut particion = vec![0u8; 44];
    particion.extend(gzip(&part));

    let mut tabla = vec![0x83, 0x05, 2, 0, 0, 0];
    for id in [100u64, 200] {
        tabla.extend(id.to_le_bytes());
        tabla.extend([0u8; 12]);
        tabla.extend(id.to_le_bytes());
        tabla.extend(u64::MAX.to_le_bytes());
        tabla.extend([0u8; 4]);
    }
    let mut elem = vec![0u8; 8];
    elem.extend(gzip(&tabla));

    let mut bfi = vec![14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0];
    bfi.extend(utf16("2024"));
    bfi.push(0);
    bfi.extend(b"\r\n");
    bfi.extend(utf16(
        "Worksharing: Not enabled\r\nFormat: 2024\r\nBuild: 20230308_1635(x64)\r\nUnique Document GUID: 6110d753-c225-4bf1-a2cf-db67d4326c41\r\n",
    ));
    construir_cfb(&[
        ("BasicFileInfo", bfi),
        ("Formats/Latest", formatos),
        ("Global/ElemTable", elem),
        ("Partitions/5", particion),
    ])
}

/// AUDITORIA: n muros, cada uno con `caras` caras cuadradas.
pub fn modelo_sintetico_n(n: usize, caras: usize) -> Vec<u8> {
    // Etiquetas: el orden de definicion desde 12.
    const IDENT: u16 = 12;
    const EID: u16 = 13;
    const OUTLINE: u16 = 14;
    const CLASSDEF: u16 = 15;
    const HEADER: u16 = 16;
    const ELEMENT: u16 = 17;
    const LEVEL: u16 = 18;
    const PLANE: u16 = 19;
    const PVSD: u16 = 20;
    const PVD: u16 = 21;
    const SWALL: u16 = 22;
    const GELEMENT: u16 = 23;
    const GEOMETRY: u16 = 24;
    const FACE: u16 = 25;
    const LOOP: u16 = 26;
    const EDGE: u16 = 27;
    const EDGEPNT: u16 = 28;
    let clases = vec![
        ("Identifier", 0, vec![("m_id64", t::u64())]),
        ("ElementId", 0, vec![("m_id", t::valor(IDENT))]),
        ("Outline", 0, vec![("m_minmax", t::matriz(2, 3))]),
        ("ClassDefinitionRef", 0, vec![("m_ref", t::clase())]),
        (
            "ElementHeader",
            0,
            vec![
                ("m_categroryId", t::valor(EID)),
                ("m_classDef", t::valor(CLASSDEF)),
                ("m_pBBox", t::puntero()),
            ],
        ),
        (
            "Element",
            0,
            vec![
                ("m_pParamValueSetDouble", t::puntero()),
                ("m_id", t::valor(EID)),
                ("m_assocLevelId", t::valor(EID)),
                ("m_createdPhaseId", t::valor(EID)),
            ],
        ),
        (
            "Level",
            ELEMENT,
            vec![("m_text", t::cadena()), ("m_pSurface", t::puntero())],
        ),
        (
            "Plane",
            0,
            vec![
                ("m_origin", t::vec_f64(3)),
                ("m_xVec", t::vec_f64(3)),
                ("m_yVec", t::vec_f64(3)),
            ],
        ),
        (
            "ParamValueSetDouble",
            0,
            vec![("m_paramSet", t::mapa_valores(PVD))],
        ),
        (
            "ParamValueDouble",
            0,
            vec![("m_value", t::f64()), ("m_paramId", t::valor(EID))],
        ),
        ("SWall", ELEMENT, vec![]),
        (
            "GElement",
            0,
            vec![
                ("m_subNodes", t::mapa_punteros()),
                ("m_bBox", t::matriz(2, 3)),
            ],
        ),
        (
            "Geometry",
            0,
            vec![
                ("m_pFaces", t::mapa_punteros()),
                ("m_pEdges", t::mapa_punteros()),
            ],
        ),
        (
            "Face",
            0,
            vec![("m_pSurf", t::puntero()), ("m_pFirstLoop", t::puntero())],
        ),
        (
            "EdgeLoop",
            0,
            vec![("m_nextLoop", t::puntero()), ("m_next", t::debil())],
        ),
        (
            "Edge",
            0,
            vec![
                ("m_pFace", t::vec_debiles(2)),
                ("m_next", t::vec_debiles(2)),
                ("m_firstAndLastEdgePnts", t::vec_valores(2, EDGEPNT)),
            ],
        ),
        ("EdgePnt", 0, vec![("uv", t::matriz(2, 2))]),
    ];
    let formatos = gzip(&esquema_de(&clases));

    let cabecera = |cat: i64, clase: u16, caja: [f64; 6]| {
        Obj::default()
            .u16(HEADER)
            .id(cat)
            .u16(clase)
            .nuevo(u32::MAX, OUTLINE)
            .f(&caja)
            .0
    };
    let mut part = Vec::new();
    part.extend(registro(
        100,
        None,
        &cabecera(-2_000_240, LEVEL, [0.0, 0.0, 10.0, 0.0, 0.0, 10.0]),
    ));
    for w in 0..n {
        part.extend(registro(
            200 + w as u64,
            None,
            &cabecera(-2_000_011, SWALL, [0.0, 0.0, 0.0, 4.0, 4.0, caras as f64]),
        ));
    }
    part.extend([0xFFu8; 8]);
    part.extend([0u8; 8]);
    let nivel = Obj::default()
        .u16(LEVEL)
        .u32(0)
        .id(100)
        .id(-1)
        .id(-1)
        .cadena("Nivel 1")
        .nuevo(u32::MAX, PLANE)
        .f(&[0.0, 0.0, 10.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    part.extend(registro(100, Some(0x1234), &nivel.0));
    let esquinas = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
    for w in 0..n {
        let id = 200 + w as i64;
        let muro = Obj::default()
            .u16(SWALL)
            .nuevo(u32::MAX, PVSD)
            .id(id)
            .id(100)
            .id(3)
            .u32(1)
            .f(&[3.5])
            .id(-1_001_300);
        part.extend(registro(id as u64, Some(0x5678), &muro.0));
        // marcas: cara k = 3 + 6k, lazo = +1, aristas = +2..+5
        let m = |k: usize| 3 + 6 * k as u32;
        let mut g = Obj::default()
            .u16(GELEMENT)
            .u32(1)
            .nuevo(u32::MAX, GEOMETRY)
            .f(&[0.0, 0.0, 0.0, 4.0, 4.0, caras as f64])
            .u32(caras as u32);
        for k in 0..caras {
            g = g.nuevo(m(k), FACE);
        }
        g = g.u32(4 * caras as u32);
        for k in 0..caras {
            for e in 0..4 {
                g = g.nuevo(m(k) + 2 + e, EDGE);
            }
        }
        for k in 0..caras {
            g = g.nuevo(u32::MAX, PLANE).nuevo(m(k) + 1, LOOP);
        }
        for k in 0..caras {
            for e in 0..4u32 {
                let siguiente = if e == 3 { m(k) + 2 } else { m(k) + 3 + e };
                let (a, b) = (esquinas[e as usize], esquinas[(e as usize + 1) % 4]);
                g = g
                    .u32(m(k))
                    .u32(0)
                    .u32(siguiente)
                    .u32(0)
                    .f(&[a[0], a[1], 0.0, 0.0])
                    .f(&[b[0], b[1], 0.0, 0.0]);
            }
        }
        for k in 0..caras {
            g = g
                .f(&[0.0, 0.0, k as f64, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0])
                .u32(0)
                .u32(m(k) + 2);
        }
        part.extend(registro(id as u64, Some(0x9abc), &g.0));
    }
    let mut particion = vec![0u8; 44];
    particion.extend(gzip(&part));

    let ids: Vec<u64> = std::iter::once(100u64)
        .chain((0..n as u64).map(|w| 200 + w))
        .collect();
    let mut tabla = vec![0x83, 0x05];
    tabla.extend((ids.len() as u32).to_le_bytes());
    for id in ids {
        tabla.extend(id.to_le_bytes());
        tabla.extend([0u8; 12]);
        tabla.extend(id.to_le_bytes());
        tabla.extend(u64::MAX.to_le_bytes());
        tabla.extend([0u8; 4]);
    }
    let mut elem = vec![0u8; 8];
    elem.extend(gzip(&tabla));

    let mut bfi = vec![14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0];
    bfi.extend(utf16("2024"));
    bfi.push(0);
    bfi.extend(b"\r\n");
    bfi.extend(utf16(
        "Worksharing: Not enabled\r\nFormat: 2024\r\nBuild: 20230308_1635(x64)\r\nUnique Document GUID: 6110d753-c225-4bf1-a2cf-db67d4326c41\r\n",
    ));
    construir_cfb(&[
        ("BasicFileInfo", bfi),
        ("Formats/Latest", formatos),
        ("Global/ElemTable", elem),
        ("Partitions/5", particion),
    ])
}

pub fn revit_sintetico() -> Vec<u8> {
    let mut bfi = vec![14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0];
    bfi.extend(utf16("2024"));
    bfi.push(0);
    bfi.extend(b"\r\n");
    bfi.extend(utf16(
        "Worksharing: Central\r\nUsername: max\r\nCentral Model Path: \\\\srv\\obra.rvt\r\nFormat: 2024\r\nBuild: 20230308_1635(x64)\r\nLast Save Path: C:\\obra.rvt\r\nLocale when saved: ESP\r\nUnique Document GUID: 6110d753-c225-4bf1-a2cf-db67d4326c41\r\nUnique Document Increments: 7\r\nIsSingleUserCloudModel: ",
    ));
    bfi.extend(b"False\0");
    bfi.extend(utf16("\r\nAuthor: Autodesk Revit\r\n"));

    let atom = br#"<?xml version="1.0" encoding="UTF-8"?><entry xmlns="http://www.w3.org/2005/Atom" xmlns:A="urn:schemas-autodesk-com:partatom"><title>mesa</title><id>x</id><updated>2023-03-27T11:56:02Z</updated><A:taxonomy><term>adsk:revit</term><label>Autodesk Revit</label></A:taxonomy><category><term>23.40.20.14.17</term><scheme>std:oc1</scheme></category><category><term>Furniture</term><scheme>adsk:revit:grouping</scheme></category><link rel="design-2d" type="application/rfa" href="."><A:design-file><A:title>mesa.rfa</A:title><A:product>Revit</A:product><A:product-version>2024</A:product-version></A:design-file></link><A:features><A:feature><A:title>Family Parameters</A:title><A:group><A:title>Identity Data</A:title><OmniClass_Number displayName="OmniClass Number" type="system" typeOfParameter="Text">23.40.20.14.17</OmniClass_Number></A:group></A:feature></A:features><A:family type="user"><A:variationCount>1</A:variationCount><A:part type="user"><title>0610 x 0915mm</title><Width type="custom" typeOfParameter="Length" units="mm">915.00</Width></A:part></A:family></entry>"#.to_vec();

    let mut vista = vec![0x62, 0x19, 0x22, 0x05];
    vista.extend([0u8; 300]);
    vista.extend(png_minimo());
    vista.extend([0xAAu8; 20]); // basura despues de IEND

    let mut tabla = vec![0x83, 0x05, 3, 0, 0, 0];
    for id in [0u64, 7, 20] {
        tabla.extend(id.to_le_bytes());
        tabla.extend([0u8; 12]);
        tabla.extend(id.to_le_bytes());
        let dueno = if id == 20 { 7u64 } else { u64::MAX };
        tabla.extend(dueno.to_le_bytes());
        tabla.extend([0u8; 4]);
    }
    let mut elem = vec![0u8; 8];
    elem.extend(gzip(&tabla));

    let mut part = vec![0u8; 44];
    part.extend(gzip(&[1u8; 70_000]));
    part.extend(gzip(b"segundo miembro"));
    part.extend(gzip(
        &(0..200_000u32).map(|x| (x % 251) as u8).collect::<Vec<_>>(),
    ));

    // Esquema: dos clases, «Element» y «Plane» (etiquetas 12 y 13).
    let mut esq = Vec::new();
    for nombre in ["Element", "Plane"] {
        esq.extend(0u16.to_le_bytes());
        esq.extend((nombre.len() as u16).to_le_bytes());
        esq.extend(nombre.as_bytes());
        esq.extend(0u16.to_le_bytes()); // sin base
        esq.extend(1u32.to_le_bytes()); // version
        esq.extend(0u32.to_le_bytes()); // campos
        esq.extend(0u32.to_le_bytes()); // GUID
    }
    esq.extend([0u8; 4]);
    let formatos = gzip(&esq);

    let mut pt = vec![0x0c, 0x0a, 1, 0, 0, 0];
    pt.extend([0u8; 30]);
    pt.extend(9u32.to_le_bytes());
    pt.extend(utf16("Workset 1"));
    let mut tabla_part = vec![0u8; 8];
    tabla_part.extend(gzip(&pt));

    construir_cfb(&[
        ("BasicFileInfo", bfi),
        ("PartAtom", atom),
        ("RevitPreview4.0", vista),
        ("Formats/Latest", formatos),
        ("Global/ElemTable", elem),
        ("Global/PartitionTable", tabla_part),
        ("Partitions/67", part),
        ("Partitions/100", gzip(b"otra")),
    ])
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::grafo::objeto::{BLOQUE, Lector, Objeto, Planos, Valor};

    /// Una clase con un arreglo de bytes (`m_bytes`, como la imagen de un
    /// `ARasterImage`) y un entero detras, leida con `n` bytes.
    fn con_bytes(n: usize) -> (Vec<Valor>, usize, usize) {
        let clases = vec![
            ("Identifier", 0, vec![("m_id64", t::u64())]),
            (
                "Imagen",
                0,
                vec![
                    ("m_bytes", vec![0x02, 0x50, 0, 0]),
                    ("m_ancho", vec![4, 0, 0, 0]),
                ],
            ),
        ];
        let e = crate::esquema::leer(&esquema_de(&clases));
        let etiqueta = e.por_nombre("Imagen").map(|c| c.etiqueta).unwrap_or(0);
        let mut d = (n as u32).to_le_bytes().to_vec();
        d.extend((0..n).map(|k| (k % 251) as u8));
        d.extend(640u32.to_le_bytes());
        let mut planos = Planos::para(&e);
        let (l, fallo) = Lector::nuevo(&d, 0, &e, &mut planos).leer_parcial(etiqueta);
        assert!(fallo.is_none(), "{fallo:?}");
        let raiz = l.raiz().cloned().unwrap_or(Objeto {
            clase: 0,
            campos: Box::default(),
            inicio: 0,
        });
        (raiz.campos.into_vec(), l.fin, d.len())
    }

    #[test]
    fn un_bloque_grande_de_bytes_no_es_una_lista_de_valores() {
        // Corto: una lista de enteros, como siempre.
        let (campos, fin, largo) = con_bytes(100);
        assert_eq!(fin, largo);
        assert_eq!(campos[0].como_lista().len(), 100);
        assert_eq!(campos[0].como_lista()[7], Valor::Entero(7));
        assert_eq!(campos[1], Valor::Entero(640));
        // Justo por debajo del bloque, todavia lista.
        let (campos, ..) = con_bytes(BLOQUE - 1);
        assert_eq!(campos[0].como_lista().len(), BLOQUE - 1);
        // Desde el bloque: los mismos bytes, uno por byte, y lo de detras
        // se lee igual.
        for n in [BLOQUE, 2_000_000] {
            let (campos, fin, largo) = con_bytes(n);
            assert_eq!(fin, largo);
            let b = campos[0].como_bytes().expect("bytes");
            assert_eq!(b.len(), n);
            assert!(b.iter().enumerate().all(|(k, x)| *x == (k % 251) as u8));
            assert!(campos[0].como_lista().is_empty());
            assert_eq!(campos[1], Valor::Entero(640));
        }
    }

    /// El grafo de un elemento grande son cientos de miles de objetos: lo
    /// que ocupa cada uno es el pico de memoria de la lectura.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn un_valor_son_24_bytes_y_un_objeto_32() {
        assert_eq!(std::mem::size_of::<Valor>(), 24);
        assert_eq!(std::mem::size_of::<Objeto>(), 32);
    }
}
