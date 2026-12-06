//! **Una vista rápida de los binarios de CSI** (`.sdb`, `.edb`, `.fdb`, `.bdb` y sus copias `.sbk`, `.ebk`, `.fbk`,
//! `.bbk`) sin el programa: los nudos, las barras y las áreas con su posición, los pisos de ETABS, las unidades y
//! los nombres de materiales, secciones, patrones, casos, combinaciones y diafragmas; de ETABS, además (29-nov-2026),
//! la sección de cada barra con su forma y sus medidas, el espesor de las áreas, los apoyos, las cargas y los ejes
//! ([`crate::etabs_binario`]). **No** se leen los resultados (ni, en SAP2000, las secciones de cada barra): para eso
//! hay que exportar a texto (`.s2k`, `.e2k`…).
//!
//! Lo que se sabe del formato sale **solo de mirar archivos de ejemplo públicos** como datos (ver
//! `docs/modelos-estructurales.md` y `PROCEDENCIA.md`); no se usó código de nadie:
//!
//! - Tras la cabecera de 48 bytes y la miniatura PNG viene **un gzip** (SAP2000, CSiBridge, SAFE, ETABS hasta
//!   2018) o **una tabla de 10 desplazamientos y luego el gzip** (ETABS 2019 en adelante).
//! - Descomprimido, el modelo es una sucesión de **registros**: un byte `01`, el nombre de su clase (un byte de
//!   largo y el texto: `S_POINTOBJECTS`, `Joint`, `Frame`, `Shell`, `Story`…), un entero de 4 bytes con la versión
//!   del registro y sus campos: textos con su largo delante (un entero de 7 bits por byte), enteros de 4 bytes,
//!   reales de 8 bytes, todo en *little-endian*.
//! - **Dos familias**: la de SAP2000, CSiBridge y SAFE (`S_POINTOBJECTS`, `S_LINEOBJECTS`, `S_AREAOBJECTS`, con
//!   las coordenadas de cada nudo y los índices de los nudos de cada barra y área) y la de ETABS (`Joint` con sus
//!   coordenadas, `Frame` y `Shell` con los índices de sus `Joint` y sus tramos `CurveData` con coordenadas).
//!
//! Como la disposición de los campos cambia con las versiones, cada cosa se lee **comprobándola**: las coordenadas
//! tienen que ser reales razonables, los índices tienen que caer en la lista, y los de una barra tienen que dar las
//! mismas coordenadas que su tramo `CurveData` cuando lo trae; lo que no cuadra no se dibuja y se avisa.
//!
//! Se lee **por trozos** ([`crate::inflar`]): un modelo de 200 MB descomprimido no se tiene nunca entero en memoria.

use std::collections::HashMap;

use crate::binario::InfoBinario;
use crate::modelo::*;
use crate::unidades::Unidades;

/// Lo más que se descomprime (un modelo de ETABS de 19 MB son 225 MB).
pub const TOPE_DESCOMPRIMIDO: u64 = 2_000_000_000;

/// Lo que se mira de cada registro, desde su nombre de clase.
const VENTANA_REGISTRO: usize = 16384;

/// Qué es cada clase de registro que interesa.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Clase {
    PuntoS,
    LineaS,
    AreaS,
    RestriccionS,
    Unidades,
    Junta,
    LineaE,
    AreaE,
    Piso,
    Material,
    SeccionBarra,
    SeccionArea,
    Patron,
    Caso,
    Combinacion,
    Diafragma,
    // ETABS, lo de cada cosa (ver [`crate::etabs_binario`]).
    MaterialE,
    SeccionE,
    PropiedadE,
    PatronE,
    RestriccionE,
    CargaNudo,
    CargaArea,
    Eje,
}

const CLASES: &[(&str, Clase)] = &[
    ("S_POINTOBJECTS", Clase::PuntoS),
    ("S_LINEOBJECTS", Clase::LineaS),
    ("S_AREAOBJECTS", Clase::AreaS),
    ("S_AAREAOBJECTS", Clase::AreaS),
    ("TYRestraint", Clase::RestriccionS),
    ("S_ProjectStartUp", Clase::Unidades),
    ("ProjectStartup", Clase::Unidades),
    ("Joint", Clase::Junta),
    ("Frame", Clase::LineaE),
    ("Shell", Clase::AreaE),
    ("Story", Clase::Piso),
    ("S_Material", Clase::Material),
    ("MaterialProperty", Clase::MaterialE),
    ("SECTIONARRAY", Clase::SeccionBarra),
    ("FrameSection", Clase::SeccionE),
    ("SHELLSECTIONARRAY", Clase::SeccionArea),
    ("ShellProperty", Clase::PropiedadE),
    ("LOADPATTERNARRAY", Clase::Patron),
    ("LoadPattern", Clase::PatronE),
    ("ANALYSISCASEARRAY", Clase::Caso),
    ("LoadCase", Clase::Caso),
    ("COMBOARRAY", Clase::Combinacion),
    ("Combo", Clase::Combinacion),
    ("Diaphragm", Clase::Diafragma),
    ("JointRestraint", Clase::RestriccionE),
    ("JointForceLoad", Clase::CargaNudo),
    ("ShellUniformLoad", Clase::CargaArea),
    ("Guide", Clase::Eje),
];

/// Un texto con su largo delante (entero de 7 bits por byte, como los de .NET), desde `p`.
pub(crate) fn cadena(b: &[u8], p: usize) -> Option<(&[u8], usize)> {
    let mut n: usize = 0;
    let mut q = p;
    for k in 0..3 {
        let c = *b.get(q)?;
        q += 1;
        n |= ((c & 0x7F) as usize) << (7 * k);
        if c & 0x80 == 0 {
            break;
        }
        if k == 2 {
            return None;
        }
    }
    let t = b.get(q..q + n)?;
    Some((t, q + n))
}

pub(crate) fn imprimible(t: &[u8]) -> bool {
    !t.is_empty() && t.len() <= 255 && t.iter().all(|&c| c >= 0x20 && c != 0x7F)
}

pub(crate) fn es_guid(t: &[u8]) -> bool {
    t.len() == 36
        && t.iter().enumerate().all(|(i, &c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

pub(crate) fn texto(t: &[u8]) -> String {
    match std::str::from_utf8(t) {
        Ok(s) => s.to_string(),
        Err(_) => t.iter().map(|&c| c as char).collect(),
    }
}

/// **El nombre de un registro**: el primer texto de sus campos (saltando un GUID delante, o un byte de marca).
/// Devuelve el nombre y dónde acaba.
pub(crate) fn nombre(cuerpo: &[u8]) -> Option<(String, usize)> {
    let mut intentos: Vec<usize> = vec![0];
    if cuerpo.first() == Some(&1) {
        intentos.push(1);
    }
    for p in intentos {
        let Some((t, q)) = cadena(cuerpo, p) else {
            continue;
        };
        if es_guid(t) {
            if let Some((t2, q2)) = cadena(cuerpo, q)
                && imprimible(t2)
            {
                return Some((texto(t2), q2));
            }
            continue;
        }
        if imprimible(t) {
            return Some((texto(t), q));
        }
    }
    None
}

#[inline]
pub(crate) fn u32_en(b: &[u8], p: usize) -> Option<u32> {
    b.get(p..p + 4)
        .map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}

#[inline]
pub(crate) fn f64_en(b: &[u8], p: usize) -> Option<f64> {
    b.get(p..p + 8)
        .map(|x| f64::from_le_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]]))
}

/// Un real que puede ser una coordenada: finito, no un número de los que salen de leer bytes torcidos.
#[inline]
pub(crate) fn razonable(x: f64) -> bool {
    x.is_finite() && x.abs() < 1e8 && (x == 0.0 || x.abs() > 1e-30)
}

pub(crate) fn terna(b: &[u8], p: usize) -> Option<[f64; 3]> {
    let p3 = [f64_en(b, p)?, f64_en(b, p + 8)?, f64_en(b, p + 16)?];
    p3.iter().all(|x| razonable(*x)).then_some(p3)
}

/// Una lista de índices `01 · n · n × u32` en los primeros bytes de un registro.
fn indices(b: &[u8], hasta: usize, nmin: u32, nmax: u32) -> Option<Vec<u32>> {
    let fin = hasta.min(b.len());
    for d in 0..fin {
        if b[d] != 1 {
            continue;
        }
        let Some(n) = u32_en(b, d + 1) else { break };
        if n < nmin || n > nmax {
            continue;
        }
        let mut v = Vec::with_capacity(n as usize);
        for k in 0..n as usize {
            match u32_en(b, d + 5 + 4 * k) {
                Some(i) if (1..=50_000_000).contains(&i) => v.push(i),
                _ => break,
            }
        }
        if v.len() == n as usize {
            let mut w = v.clone();
            w.sort_unstable();
            w.dedup();
            if w.len() >= 2 {
                return Some(v);
            }
        }
    }
    None
}

/// Los tramos `CurveData` de un registro: el primer y el último punto de cada uno.
fn tramos(b: &[u8], hasta: usize, max: usize) -> Vec<([f64; 3], [f64; 3])> {
    let mut v = Vec::new();
    let fin = hasta.min(b.len());
    let mut p = 0;
    while p < fin && v.len() < max {
        let Some(k) = buscar(&b[p..fin], b"CurveData") else {
            break;
        };
        let q = p + k + 9;
        p = q;
        // Tras el nombre y su versión, las tres listas x[], y[], z[] (01 · n · n reales), en los bytes que siguen.
        let hasta_l = (q + 160).min(b.len());
        let mut d = q;
        while d < hasta_l {
            if b[d] == 1
                && let Some(n) = u32_en(b, d + 1)
                && (2..=4096).contains(&n)
            {
                let n = n as usize;
                let lista = |o: usize| -> Option<Vec<f64>> {
                    if b.get(o) != Some(&1) || u32_en(b, o + 1)? as usize != n {
                        return None;
                    }
                    (0..n)
                        .map(|i| f64_en(b, o + 5 + 8 * i).filter(|x| razonable(*x)))
                        .collect()
                };
                let paso = 5 + 8 * n;
                if let (Some(x), Some(y), Some(z)) =
                    (lista(d), lista(d + paso), lista(d + 2 * paso))
                {
                    v.push(([x[0], y[0], z[0]], [x[n - 1], y[n - 1], z[n - 1]]));
                    p = d + 3 * paso;
                    break;
                }
            }
            d += 1;
        }
    }
    v
}

pub(crate) fn buscar(h: &[u8], aguja: &[u8]) -> Option<usize> {
    if aguja.is_empty() || h.len() < aguja.len() {
        return None;
    }
    let a0 = aguja[0];
    let mut i = 0;
    while i + aguja.len() <= h.len() {
        {
            let k = h[i..h.len() - aguja.len() + 1]
                .iter()
                .position(|&c| c == a0)?;
            i += k;
            if &h[i..i + aguja.len()] == aguja {
                return Some(i);
            }
            i += 1;
        }
    }
    None
}

struct LineaCruda {
    nombre: String,
    indices: Option<(u32, u32)>,
    tramo: Option<([f64; 3], [f64; 3])>,
    /// ETABS: su etiqueta, piso, sección, giro, punto de inserción y orientación.
    datos: crate::etabs_binario::DatosDeBarra,
    /// De la familia de ETABS (índices en `Joint`) o de la de SAP2000 (en `S_POINTOBJECTS`).
    de_juntas: bool,
}

struct AreaCruda {
    nombre: String,
    indices: Option<Vec<u32>>,
    poligono: Vec<[f64; 3]>,
    /// ETABS: su etiqueta, su piso y su propiedad (números desde 1).
    etiqueta: Option<u32>,
    piso: Option<u32>,
    propiedad: Option<u32>,
    de_juntas: bool,
}

/// Lo que se va sacando de los registros, mientras llegan los trozos.
#[derive(Default)]
struct Escaner {
    pend: Vec<u8>,
    /// Si ya se miró el principio (las tres cabeceras y, en SAFE, las unidades sueltas).
    principio: bool,
    unidades_s: Option<u32>,
    unidades_e: Option<(u32, u32, u32)>,
    puntos: Vec<(String, Option<[f64; 3]>)>,
    juntas: Vec<(String, [u8; 112], u32)>,
    lineas: Vec<LineaCruda>,
    areas: Vec<AreaCruda>,
    restricciones: Vec<(u32, [bool; 6])>,
    pisos: Vec<(String, f64, f64)>,
    nombres: HashMap<&'static str, Vec<String>>,
    // ETABS: lo de cada cosa, en el orden del archivo (las barras y áreas los nombran por su número).
    materiales_e: Vec<(String, Option<u32>)>,
    secciones_e: Vec<crate::etabs_binario::SeccionCruda>,
    propiedades_e: Vec<crate::etabs_binario::PropiedadDeArea>,
    pisos_crudos: Vec<String>,
    patrones_e: Vec<String>,
    /// (junta, en su lista sin filtrar), lo impedido.
    restricciones_e: Vec<(usize, [bool; 6])>,
    cargas_nudo: Vec<(usize, u32, [f64; 6])>,
    /// (área, en su lista), patrón, dirección, valor.
    cargas_area: Vec<(usize, u32, u32, f64)>,
    /// El área de ETABS que se está mirando (las cargas van dentro de su registro).
    ultima_area: Option<usize>,
    ejes_e: Vec<(String, [f64; 4])>,
    registros: usize,
    /// La versión del registro que se está mirando.
    version: u32,
}

/// El margen que se deja sin mirar al final de cada trozo (para que cada registro quepa entero).
const MARGEN: usize = VENTANA_REGISTRO + 64;

impl Escaner {
    fn recibir(&mut self, t: &[u8]) {
        self.pend.extend_from_slice(t);
        if self.pend.len() > MARGEN {
            let hasta = self.pend.len() - MARGEN;
            // Se quita lo ya mirado y se sigue justo donde se quedó: nada se mira dos veces (un registro mirado
            // dos veces correría los índices de todos los que vienen detrás).
            let sigue = self.mirar(hasta).min(self.pend.len());
            self.pend.drain(..sigue);
        }
    }

    fn terminar(&mut self) {
        let n = self.pend.len();
        self.mirar(n);
        self.pend.clear();
    }

    /// Mira los registros que empiezan antes de `hasta` (desde el principio de `pend`, que es donde se quedó la
    /// vez anterior); devuelve dónde seguir.
    fn mirar(&mut self, hasta: usize) -> usize {
        let b = std::mem::take(&mut self.pend);
        if !self.principio && b.len() >= 60 {
            self.principio = true;
            // Las tres cabeceras (16 bytes cada una con su largo delante) y, en SAFE 2016, las unidades sueltas.
            let mut p = 0;
            for _ in 0..3 {
                match cadena(&b, p) {
                    Some((_, q)) => p = q,
                    None => break,
                }
            }
            if b.get(p) != Some(&1)
                && let Some(u) = u32_en(&b, p)
                && (1..=16).contains(&u)
            {
                self.unidades_s = Some(u);
            }
        }
        let mut i = 0;
        let fin = hasta.min(b.len());
        while i < fin {
            let Some(k) = b[i..fin].iter().position(|&c| c == 1) else {
                break;
            };
            i += k;
            let largo = *b.get(i + 1).unwrap_or(&0) as usize;
            if (5..=17).contains(&largo)
                && let Some(nombre) = b.get(i + 2..i + 2 + largo)
                && let Some(&(_, clase)) = CLASES
                    .iter()
                    .find(|(n, _)| n.len() == largo && n.as_bytes() == nombre)
                && let Some(v) = u32_en(&b, i + 2 + largo)
                && v <= 200
            {
                let desde = i + 2 + largo + 4;
                let cuerpo = &b[desde..(desde + VENTANA_REGISTRO).min(b.len())];
                self.version = v;
                self.registro(clase, cuerpo);
                self.registros += 1;
                i = desde;
                continue;
            }
            i += 1;
        }
        self.pend = b;
        i.max(fin)
    }

    fn registro(&mut self, clase: Clase, c: &[u8]) {
        match clase {
            Clase::Unidades => {
                // SAP2000: un entero (el eUnits de su API); ETABS: un GUID y tres enteros (fuerza, longitud, temp.).
                if let Some((t, q)) = cadena(c, 0)
                    && es_guid(t)
                {
                    if let (Some(a), Some(b), Some(d)) =
                        (u32_en(c, q), u32_en(c, q + 4), u32_en(c, q + 8))
                    {
                        self.unidades_e = Some((a, b, d));
                    }
                } else if let Some(u) = u32_en(c, 0)
                    && (1..=16).contains(&u)
                {
                    self.unidades_s = Some(u);
                }
            }
            Clase::PuntoS => {
                let Some((n, q)) = nombre(c) else {
                    self.puntos.push((String::new(), None));
                    return;
                };
                // 38 bytes, un texto (el GUID, o vacío), 4 bytes y las coordenadas.
                let mut p = cadena(c, q + 38).and_then(|(_, r)| terna(c, r + 4));
                if p.is_none() {
                    // Si no, la primera terna razonable que va repetida justo detrás (así las guarda).
                    p = (0..160).find_map(|o| {
                        let t = terna(c, q + o)?;
                        let otra = c.get(q + o + 24..q + o + 48)?;
                        (t != [0.0; 3] && c.get(q + o..q + o + 24)? == otra).then_some(t)
                    });
                }
                self.puntos.push((n, p));
            }
            Clase::Junta => {
                // Siempre a la lista (las barras y áreas las nombran por su lugar en ella), aunque no se lea su nombre.
                let (n, q) = nombre(c).unwrap_or_default();
                let mut crudo = [0u8; 112];
                let r = &c[q.min(c.len())..];
                let k = r.len().min(112);
                crudo[..k].copy_from_slice(&r[..k]);
                self.juntas.push((n, crudo, self.version));
            }
            Clase::LineaS | Clase::LineaE => {
                let Some((n, q)) = nombre(c) else { return };
                let r = &c[q..];
                let ix = indices(r, 200, 2, 2).map(|v| (v[0], v[1]));
                let tramo = tramos(r, 2000, 1).into_iter().next();
                let datos = if clase == Clase::LineaE {
                    crate::etabs_binario::datos_de_barra(
                        r,
                        tramo.map(|(a, b)| crate::modelo::distancia(a, b)),
                    )
                } else {
                    Default::default()
                };
                self.lineas.push(LineaCruda {
                    nombre: n,
                    indices: ix,
                    tramo,
                    datos,
                    de_juntas: clase == Clase::LineaE,
                });
            }
            Clase::AreaS | Clase::AreaE => {
                let Some((n, q)) = nombre(c) else { return };
                let r = &c[q..];
                let ix = indices(r, 300, 3, 64);
                // Los tramos de sus bordes, hasta el registro siguiente de la misma clase.
                let fin = buscar(
                    r,
                    if clase == Clase::AreaE {
                        b"\x01\x05Shell"
                    } else {
                        b"OBJECTS"
                    },
                )
                .unwrap_or(r.len());
                let poligono: Vec<[f64; 3]> = tramos(r, fin, 64).into_iter().map(|t| t.0).collect();
                let e = clase == Clase::AreaE;
                let propiedad = if e {
                    crate::etabs_binario::propiedad_de_area_en(&r[..fin], &poligono)
                } else {
                    None
                };
                self.areas.push(AreaCruda {
                    nombre: n,
                    indices: ix,
                    poligono,
                    etiqueta: if e {
                        u32_en(r, 0).filter(|x| (1..=10_000_000).contains(x))
                    } else {
                        None
                    },
                    piso: if e {
                        u32_en(r, 4).filter(|x| (1..=10_000).contains(x))
                    } else {
                        None
                    },
                    propiedad,
                    de_juntas: e,
                });
                self.ultima_area = e.then(|| self.areas.len() - 1);
            }
            Clase::RestriccionS => {
                // 01 · índice del nudo · 01 · 6 · seis bytes 0/1.
                if c.first() == Some(&1)
                    && let Some(i) = u32_en(c, 1)
                    && c.get(5) == Some(&1)
                    && u32_en(c, 6) == Some(6)
                    && let Some(g) = c.get(10..16)
                    && g.iter().all(|x| *x <= 1)
                {
                    let mut r = [false; 6];
                    for k in 0..6 {
                        r[k] = g[k] == 1;
                    }
                    self.restricciones.push((i, r));
                }
            }
            Clase::Piso => {
                let Some((n, q)) = nombre(c) else { return };
                self.pisos_crudos.push(n.clone());
                if let (Some(h), Some(z)) = (f64_en(c, q + 4), f64_en(c, q + 12))
                    && h.is_finite()
                    && z.is_finite()
                    && h.abs() < 1e7
                    && z.abs() < 1e8
                {
                    self.pisos.push((n, h, z));
                }
            }
            Clase::MaterialE => {
                if let Some((n, t)) = crate::etabs_binario::material(c) {
                    self.materiales_e.push((n.clone(), t));
                    self.nombre_de(Clase::Material, n);
                }
            }
            Clase::SeccionE => {
                if let Some(s) = crate::etabs_binario::seccion(c) {
                    self.nombre_de(Clase::SeccionBarra, s.nombre.clone());
                    self.secciones_e.push(s);
                }
            }
            Clase::PropiedadE => {
                if let Some(p) = crate::etabs_binario::propiedad_de_area(c) {
                    self.nombre_de(Clase::SeccionArea, p.nombre.clone());
                    self.propiedades_e.push(p);
                }
            }
            Clase::PatronE => {
                if let Some((n, _)) = nombre(c) {
                    self.patrones_e.push(n.clone());
                    self.nombre_de(Clase::Patron, n);
                }
            }
            Clase::RestriccionE => {
                if let (Some(r), Some(k)) = (
                    crate::etabs_binario::restriccion(c),
                    self.juntas.len().checked_sub(1),
                ) {
                    self.restricciones_e.push((k, r));
                }
            }
            Clase::CargaNudo => {
                if let (Some((p, f)), Some(k)) = (
                    crate::etabs_binario::carga_de_nudo(c),
                    self.juntas.len().checked_sub(1),
                ) && self.cargas_nudo.len() < 1_000_000
                {
                    self.cargas_nudo.push((k, p, f));
                }
            }
            Clase::CargaArea => {
                if let (Some((p, d, x)), Some(k)) =
                    (crate::etabs_binario::carga_de_area(c), self.ultima_area)
                    && self.cargas_area.len() < 1_000_000
                {
                    self.cargas_area.push((k, p, d, x));
                }
            }
            Clase::Eje => {
                if let Some(g) = crate::etabs_binario::eje(c)
                    && self.ejes_e.len() < 10_000
                {
                    self.ejes_e.push(g);
                }
            }
            Clase::Material
            | Clase::SeccionBarra
            | Clase::SeccionArea
            | Clase::Patron
            | Clase::Caso
            | Clase::Combinacion
            | Clase::Diafragma => {
                let Some((n, _)) = nombre(c) else { return };
                self.nombre_de(clase, n);
            }
        }
    }

    /// Apunta el nombre de algo definido (material, sección, patrón…) en su lista, sin repetir.
    fn nombre_de(&mut self, clase: Clase, n: String) {
        // Los que empiezan por «~» son internos del programa (del estudio de Universal Editor).
        if n.starts_with('~') {
            return;
        }
        let k = match clase {
            Clase::Material => "materiales",
            Clase::SeccionBarra => "secciones",
            Clase::SeccionArea => "secciones de área",
            Clase::Patron => "patrones",
            Clase::Caso => "casos",
            Clase::Combinacion => "combinaciones",
            _ => "diafragmas",
        };
        let v = self.nombres.entry(k).or_default();
        if v.len() < 20_000 && !v.contains(&n) {
            v.push(n);
        }
    }
}

/// Las unidades del `eUnits` de la API de CSI (documentada públicamente).
fn unidades_csi(u: u32) -> Option<&'static str> {
    Some(match u {
        1 => "lb, in, F",
        2 => "lb, ft, F",
        3 => "kip, in, F",
        4 => "kip, ft, F",
        5 => "kN, mm, C",
        6 => "kN, m, C",
        7 => "kgf, mm, C",
        8 => "kgf, m, C",
        9 => "N, mm, C",
        10 => "N, m, C",
        11 => "tonf, mm, C",
        12 => "tonf, m, C",
        13 => "kN, cm, C",
        14 => "kgf, cm, C",
        15 => "N, cm, C",
        16 => "tonf, cm, C",
        _ => return None,
    })
}

/// La unidad de longitud que hace razonable una altura de piso típica (unos 3 m).
fn longitud_por_alturas(alturas: &[f64]) -> Option<&'static str> {
    let mut h: Vec<f64> = alturas
        .iter()
        .copied()
        .filter(|x| *x > 0.0 && x.is_finite())
        .collect();
    if h.is_empty() {
        return None;
    }
    h.sort_by(f64::total_cmp);
    let mediana = h[h.len() / 2];
    [
        ("m", 1.0),
        ("cm", 0.01),
        ("mm", 0.001),
        ("in", 0.0254),
        ("ft", 0.3048),
    ]
    .into_iter()
    .min_by(|a, b| {
        (mediana * a.1 / 3.2)
            .ln()
            .abs()
            .total_cmp(&(mediana * b.1 / 3.2).ln().abs())
    })
    .map(|x| x.0)
}

/// Dónde empieza el gzip del modelo, tras la cabecera y la miniatura.
pub fn inicio_del_gzip(b: &[u8]) -> Option<usize> {
    if b.len() < 60 {
        return None;
    }
    let n = u32::from_le_bytes([b[48], b[49], b[50], b[51]]) as usize;
    let tras = if b[52..].starts_with(&[0x89, b'P', b'N', b'G']) && 52 + n <= b.len() {
        52 + n
    } else {
        48
    };
    let r = &b[tras..];
    if r.starts_with(&[0x1F, 0x8B, 8]) {
        return Some(tras);
    }
    // ETABS 2019+: cuántos trozos (u64), una versión (u64), sus desplazamientos (u64) y el gzip.
    if r.len() >= 16 {
        let cuantos = u64::from_le_bytes(r[..8].try_into().ok()?);
        if (1..=64).contains(&cuantos) {
            let g = tras + 16 + 8 * cuantos as usize;
            if b.get(g..g + 3) == Some(&[0x1F, 0x8B, 8][..]) {
                return Some(g);
            }
        }
    }
    None
}

/// **Lee la vista rápida de un binario de CSI.** `Err` con el motivo si no se puede (versión antigua sin
/// comprimir, nada reconocible dentro).
pub fn leer(b: &[u8], info: &InfoBinario) -> Result<ModeloEstructural, String> {
    let g = inicio_del_gzip(b).ok_or_else(|| {
        "es de una versión antigua del programa, guardada sin comprimir".to_string()
    })?;
    let mut e = Escaner::default();
    let r = crate::inflar::gzip(&b[g..], TOPE_DESCOMPRIMIDO, &mut |t| {
        e.recibir(t);
        true
    });
    e.terminar();
    if let Err(x) = &r
        && e.registros == 0
    {
        return Err(x.to_string());
    }
    let mut m = construir(e, info);
    if let Err(x) = r {
        m.avisos.push(format!("El archivo se leyó a medias: {x}"));
    }
    Ok(m)
}

fn formato_del_programa(p: &str) -> Formato {
    let u = p.to_ascii_uppercase();
    if u.starts_with("ETABS") {
        Formato::Etabs
    } else if u.starts_with("SAFE") {
        Formato::Safe
    } else if u.starts_with("CSIBRIDGE") {
        Formato::CsiBridge
    } else {
        Formato::Sap2000
    }
}

fn construir(mut e: Escaner, info: &InfoBinario) -> ModeloEstructural {
    let mut m = ModeloEstructural::nuevo(formato_del_programa(&info.programa));
    m.programa = Some(info.texto());

    // --- Las juntas (ETABS, SAFE): sus coordenadas en el desplazamiento que más ternas razonables da.
    // Solo las juntas de la versión de registro que más hay (una «Joint» de otra versión es otra cosa con el mismo
    // nombre de clase, y contarla correría los índices de todas las que vienen detrás).
    let mut por_version: HashMap<u32, usize> = HashMap::new();
    let mut de_cruda: Vec<Option<usize>> = Vec::new();
    for j in &e.juntas {
        *por_version.entry(j.2).or_default() += 1;
    }
    if let Some((&v, _)) = por_version
        .iter()
        .max_by_key(|(v, k)| (**k, std::cmp::Reverse(**v)))
    {
        // Dónde queda cada junta de la lista entera en la de las que se quedan (los apoyos y las cargas la nombran
        // por su lugar en la entera).
        let mut k = 0usize;
        de_cruda = e
            .juntas
            .iter()
            .map(|j| {
                (j.2 == v).then(|| {
                    k += 1;
                    k - 1
                })
            })
            .collect();
        e.juntas.retain(|j| j.2 == v);
    }
    let mut desplaza = 24usize;
    if !e.juntas.is_empty() {
        // Primero, donde la terna va repetida justo detrás (así las guarda ETABS); si no, la más razonable.
        let mut mejor = (0usize, 0usize, 24usize);
        for o in 0..=48 {
            let muestra = e.juntas.iter().take(4000);
            let repetidas = muestra
                .clone()
                .filter(|(_, c, _)| {
                    terna(c, o).is_some_and(|t| t != [0.0; 3])
                        && c.get(o..o + 24) == c.get(o + 24..o + 48)
                })
                .count();
            let razonables = muestra
                .filter(|(_, c, _)| terna(c, o).is_some_and(|t| t != [0.0; 3]))
                .count();
            if (repetidas, razonables) > (mejor.0, mejor.1)
                || ((repetidas, razonables) == (mejor.0, mejor.1) && o == 24)
            {
                mejor = (repetidas, razonables, o);
            }
        }
        desplaza = mejor.2;
    }
    let juntas: Vec<(String, Option<[f64; 3]>)> = e
        .juntas
        .iter()
        .map(|(n, c, _)| (n.clone(), terna(c, desplaza)))
        .collect();

    // --- Los pisos (ETABS), de abajo arriba y sin repetir; y el de cada número de piso del archivo (desde 1, en el
    // orden en que vienen: el de arriba primero).
    let mut pisos = std::mem::take(&mut e.pisos);
    pisos.sort_by(|a, b| a.2.total_cmp(&b.2));
    for (n, _, z) in &pisos {
        if !m.pisos.iter().any(|p| p.nombre == *n) {
            m.pisos.push(Piso {
                nombre: n.clone(),
                cota: *z,
                deducido: false,
            });
        }
    }
    let mapa_pisos: Vec<Option<usize>> = e
        .pisos_crudos
        .iter()
        .map(|n| m.pisos.iter().position(|p| p.nombre == *n))
        .collect();
    let piso_crudo = |k: Option<u32>| -> Option<usize> {
        mapa_pisos
            .get((k? as usize).checked_sub(1)?)
            .copied()
            .flatten()
    };
    let pisos_de_juntas: Vec<Option<usize>> = e
        .juntas
        .iter()
        .map(|(_, c, _)| piso_crudo(u32_en(c, 4)))
        .collect();

    // --- Los nudos: los de SAP2000 y los de ETABS, cada lista con su índice (desde 1).
    let mut de_punto: Vec<Option<usize>> = Vec::with_capacity(e.puntos.len());
    for (n, p) in &e.puntos {
        de_punto.push(p.map(|p| {
            m.nudos.push(Nudo {
                nombre: n.clone(),
                p,
                piso: None,
            });
            m.nudos.len() - 1
        }));
    }
    let mut de_junta: Vec<Option<usize>> = Vec::with_capacity(juntas.len());
    for (k, (n, p)) in juntas.iter().enumerate() {
        de_junta.push(p.map(|p| {
            m.nudos.push(Nudo {
                nombre: n.clone(),
                p,
                piso: pisos_de_juntas.get(k).copied().flatten(),
            });
            m.nudos.len() - 1
        }));
    }
    // Los nudos que salen de los tramos (cuando los índices no cuadran), sin repetir.
    let mut por_coords: HashMap<[u64; 3], usize> = HashMap::new();
    let tol = |a: [f64; 3], b: [f64; 3]| {
        let d = (a[0] - b[0])
            .abs()
            .max((a[1] - b[1]).abs())
            .max((a[2] - b[2]).abs());
        d <= 1e-6 * (1.0 + a[0].abs().max(a[1].abs()).max(a[2].abs()))
    };
    let mut nudo_en = |m: &mut ModeloEstructural, p: [f64; 3]| -> usize {
        let clave = [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()];
        *por_coords.entry(clave).or_insert_with(|| {
            m.nudos.push(Nudo {
                nombre: format!(
                    "({}, {}, {})",
                    crate::texto::corto(p[0]),
                    crate::texto::corto(p[1]),
                    crate::texto::corto(p[2])
                ),
                p,
                piso: None,
            });
            m.nudos.len() - 1
        })
    };
    let lista = |de_juntas: bool| -> &Vec<Option<usize>> {
        if de_juntas || de_punto.is_empty() {
            &de_junta
        } else {
            &de_punto
        }
    };
    let busca = |l: &Vec<Option<usize>>, i: u32| -> Option<usize> {
        l.get(i as usize - 1).copied().flatten()
    };

    // --- Las barras.
    let mut sin = 0usize;
    let mut sin_seccion = 0usize;
    let mut por_tramo = 0usize;
    let mut barras: Vec<Barra> = Vec::with_capacity(e.lineas.len());
    for l in &e.lineas {
        let lst = lista(l.de_juntas);
        let por_indices = l
            .indices
            .and_then(|(i, j)| Some((busca(lst, i)?, busca(lst, j)?)))
            .filter(|(i, j)| i != j);
        let ij = match (por_indices, l.tramo) {
            (Some((i, j)), Some((a, b))) if !(tol(m.nudos[i].p, a) && tol(m.nudos[j].p, b)) => {
                por_tramo += 1;
                Some((nudo_en(&mut m, a), nudo_en(&mut m, b)))
            }
            (Some(ij), _) => Some(ij),
            (None, Some((a, b))) if !tol(a, b) => {
                por_tramo += 1;
                Some((nudo_en(&mut m, a), nudo_en(&mut m, b)))
            }
            _ => None,
        };
        let d = &l.datos;
        let tipo = match d.orientacion {
            Some(1) => Some(TipoBarra::Columna),
            Some(2) => Some(TipoBarra::Viga),
            Some(3) => Some(TipoBarra::Arriostre),
            _ => None,
        };
        // Su etiqueta, como la enseña ETABS (C14, B230, D3), si se sabe qué es.
        let nombre = match (tipo, d.etiqueta) {
            (Some(t), Some(k)) => format!(
                "{}{k}",
                match t {
                    TipoBarra::Columna => "C",
                    TipoBarra::Viga => "B",
                    _ => "D",
                }
            ),
            _ => l.nombre.clone(),
        };
        let seccion = d
            .seccion
            .and_then(|k| e.secciones_e.get((k as usize).checked_sub(1)?))
            .map(|s| s.nombre.clone());
        if l.de_juntas && d.seccion.is_some() && seccion.is_none() {
            sin_seccion += 1;
        }
        match ij {
            Some((i, j)) if i != j => barras.push(Barra {
                nombre,
                i,
                j,
                tipo: tipo.unwrap_or(TipoBarra::Barra),
                tipo_del_archivo: tipo.is_some(),
                seccion,
                material: None,
                piso: piso_crudo(d.piso),
                angulo: d.angulo.unwrap_or(0.0),
                punto_cardinal: d.cardinal.unwrap_or(10),
            }),
            // Un registro sin índices ni tramo no es un objeto (la misma clase sale en otros sitios): no se cuenta.
            _ if l.indices.is_some() || l.tramo.is_some() => sin += 1,
            _ => {}
        }
    }
    m.barras = barras;

    // --- Las áreas.
    let mut area_de_cruda: Vec<Option<usize>> = vec![None; e.areas.len()];
    for (ka, a) in e.areas.iter().enumerate() {
        let lst = lista(a.de_juntas);
        let mut nudos: Option<Vec<usize>> = a
            .indices
            .as_ref()
            .and_then(|v| v.iter().map(|&i| busca(lst, i)).collect());
        // Si los índices no dan los mismos puntos que sus bordes (en cualquier orden), mandan los bordes.
        if let Some(ns) = &nudos
            && a.poligono.len() == ns.len()
            && !ns
                .iter()
                .all(|&i| a.poligono.iter().any(|&p| tol(m.nudos[i].p, p)))
        {
            nudos = None;
        }
        if nudos.is_none() && a.poligono.len() >= 3 {
            nudos = Some(a.poligono.iter().map(|&p| nudo_en(&mut m, p)).collect());
        }
        let Some(mut ns) = nudos else {
            if a.indices.is_some() || !a.poligono.is_empty() {
                sin += 1;
            }
            continue;
        };
        ns.dedup();
        if ns.len() >= 2 && ns.first() == ns.last() {
            ns.pop();
        }
        if ns.len() < 3 {
            sin += 1;
            continue;
        }
        let pts: Vec<[f64; 3]> = ns.iter().map(|&i| m.nudos[i].p).collect();
        let mut tipo = tipo_por_orientacion(&pts);
        let prop = a
            .propiedad
            .and_then(|k| e.propiedades_e.get((k as usize).checked_sub(1)?));
        // Una propiedad de muro en algo que no es horizontal: un muro.
        if prop.and_then(|p| p.tipo) == Some(3) && tipo == TipoArea::Area {
            tipo = TipoArea::Muro;
        }
        let nombre = match a.etiqueta {
            Some(k) => format!(
                "{}{k}",
                match tipo {
                    TipoArea::Losa => "F",
                    TipoArea::Muro => "W",
                    _ => "A",
                }
            ),
            None => a.nombre.clone(),
        };
        area_de_cruda[ka] = Some(m.areas.len());
        m.areas.push(Area {
            nombre,
            nudos: ns,
            tipo,
            tipo_del_archivo: tipo != TipoArea::Area,
            seccion: prop.map(|p| p.nombre.clone()),
            piso: piso_crudo(a.piso),
            espesor: prop.and_then(|p| p.espesor),
        });
    }

    // --- Los apoyos (SAP2000, CSiBridge, SAFE).
    for (i, r) in &e.restricciones {
        if let Some(k) = de_punto
            .get((*i as usize).wrapping_sub(1))
            .copied()
            .flatten()
            .or_else(|| {
                if de_punto.is_empty() {
                    de_junta
                        .get((*i as usize).wrapping_sub(1))
                        .copied()
                        .flatten()
                } else {
                    None
                }
            })
            && r.iter().any(|x| *x)
            && !m.apoyos.iter().any(|a| a.nudo == k)
        {
            m.apoyos.push(Apoyo {
                nudo: k,
                impedidos: *r,
                muelle: false,
            });
        }
    }

    // --- Los apoyos de ETABS: cada uno, en el registro de su junta.
    let de_la_junta = |k: usize| -> Option<usize> {
        let kk = if de_cruda.is_empty() {
            Some(k)
        } else {
            de_cruda.get(k).copied().flatten()
        };
        de_junta.get(kk?).copied().flatten()
    };
    for (k, r) in &e.restricciones_e {
        if let Some(n) = de_la_junta(*k)
            && r.iter().any(|x| *x)
            && !m.apoyos.iter().any(|a| a.nudo == n)
        {
            m.apoyos.push(Apoyo {
                nudo: n,
                impedidos: *r,
                muelle: false,
            });
        }
    }

    // --- Las cargas de ETABS: sobre nudos (fuerzas y momentos) y repartidas sobre áreas.
    let patron = |p: u32| -> String {
        (p as usize)
            .checked_sub(1)
            .and_then(|k| e.patrones_e.get(k))
            .cloned()
            .unwrap_or_else(|| format!("#{p}"))
    };
    for (k, p, f) in &e.cargas_nudo {
        let Some(n) = de_la_junta(*k) else { continue };
        const C: [&str; 6] = ["FX", "FY", "FZ", "MX", "MY", "MZ"];
        let t: Vec<String> = f
            .iter()
            .enumerate()
            .filter(|(_, x)| **x != 0.0)
            .map(|(i, x)| {
                format!(
                    "{} = {}{}",
                    C[i],
                    crate::texto::corto(*x),
                    if i < 3 { " \u{1}F" } else { " \u{1}F·\u{1}L" }
                )
            })
            .collect();
        if !t.is_empty() {
            m.cargas.push(Carga {
                patron: patron(*p),
                sobre: Sobre::Nudo(n),
                texto: t.join(" · "),
            });
        }
    }
    for (k, p, d, x) in &e.cargas_area {
        let Some(a) = area_de_cruda.get(*k).copied().flatten() else {
            continue;
        };
        m.cargas.push(Carga {
            patron: patron(*p),
            sobre: Sobre::Area(a),
            texto: format!(
                "{} \u{1}F/\u{1}L² ({})",
                crate::texto::corto(*x),
                crate::etabs_binario::direccion(*d)
            ),
        });
    }

    // --- Fuera los nudos que nada usa (ETABS guarda cada junta más de una vez).
    if !m.barras.is_empty() || !m.areas.is_empty() {
        let mut usado = vec![false; m.nudos.len()];
        for b in &m.barras {
            usado[b.i] = true;
            usado[b.j] = true;
        }
        for a in &m.areas {
            for &i in &a.nudos {
                usado[i] = true;
            }
        }
        for a in &m.apoyos {
            usado[a.nudo] = true;
        }
        let mut nuevo = vec![usize::MAX; m.nudos.len()];
        let mut nudos = Vec::with_capacity(m.nudos.len());
        for (k, n) in std::mem::take(&mut m.nudos).into_iter().enumerate() {
            if usado[k] {
                nuevo[k] = nudos.len();
                nudos.push(n);
            }
        }
        m.nudos = nudos;
        for b in m.barras.iter_mut() {
            b.i = nuevo[b.i];
            b.j = nuevo[b.j];
        }
        for a in m.areas.iter_mut() {
            for i in a.nudos.iter_mut() {
                *i = nuevo[*i];
            }
        }
        for a in m.apoyos.iter_mut() {
            a.nudo = nuevo[a.nudo];
        }
        // Las cargas de los nudos que se van, fuera.
        m.cargas.retain_mut(|c| match c.sobre {
            Sobre::Nudo(n) if nuevo[n] == usize::MAX => false,
            Sobre::Nudo(n) => {
                c.sobre = Sobre::Nudo(nuevo[n]);
                true
            }
            _ => true,
        });
    }

    // --- Las unidades.
    let alturas: Vec<f64> = pisos.iter().map(|p| p.1).collect();
    let mut deducidas = false;
    m.unidades = if let Some(t) = e.unidades_s.and_then(unidades_csi) {
        Unidades::de_texto(t)
    } else if let Some(t) = match e.unidades_e {
        Some((1, 1, 1)) => Some("lb, in, F"),
        Some((4, 3, 2)) => Some("N, mm, C"),
        _ => None,
    } {
        Unidades::de_texto(t)
    } else {
        // Por las alturas de los pisos o, sin ellos, por las de las columnas.
        let mut h = alturas.clone();
        if h.is_empty() {
            h = m
                .barras
                .iter()
                .filter_map(|b| {
                    let (p, q) = (m.nudos[b.i].p, m.nudos[b.j].p);
                    ((p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9)
                        .then(|| (p[2] - q[2]).abs())
                })
                .collect();
        }
        match longitud_por_alturas(&h) {
            Some(l) => {
                deducidas = true;
                Unidades::de("", l)
            }
            None => Unidades::desconocidas(),
        }
    };

    // Las Unidades de las cargas, ya sabidas.
    let (f, l) = (m.unidades.fuerza.clone(), m.unidades.longitud.clone());
    for c in m.cargas.iter_mut() {
        if c.texto.contains('\u{1}') {
            c.texto = if f.is_empty() || l.is_empty() {
                c.texto
                    .replace(" \u{1}F/\u{1}L²", "")
                    .replace(" \u{1}F·\u{1}L", "")
                    .replace(" \u{1}F", "")
            } else {
                c.texto.replace("\u{1}F", &f).replace("\u{1}L", &l)
            };
        }
    }

    // --- Los nombres, como tablas.
    let tabla = |n: &str, clase: &str, v: &[String]| {
        let mut t = Tabla::nueva(n, clase, &["Name"]);
        t.filas = v.iter().map(|x| vec![x.clone()]).collect();
        t
    };
    // ETABS: los materiales con su tipo, las secciones con su forma y sus medidas y las propiedades de área con su
    // espesor (sus tablas salen luego de ellos, con más columnas: `ficha::tablas_de_definiciones`).
    let nombre_de_material = |k: Option<u32>| -> Option<String> {
        e.materiales_e
            .get((k? as usize).checked_sub(1)?)
            .map(|x| x.0.clone())
    };
    let es_hormigon = |k: Option<u32>| -> bool {
        k.and_then(|k| e.materiales_e.get((k as usize).checked_sub(1)?))
            .is_some_and(|x| x.1 == Some(2))
    };
    // Solo si se entendió algo más que los nombres (una forma, un tipo de material, un espesor).
    let detallado = e.secciones_e.iter().any(|s| s.codigo.is_some())
        || e.materiales_e.iter().any(|x| x.1.is_some())
        || e.propiedades_e
            .iter()
            .any(|p| p.espesor.is_some() || p.material.is_some());
    if detallado {
        m.materiales = e
            .materiales_e
            .iter()
            .filter(|(n, _)| !n.starts_with('~'))
            .map(|(n, t)| Material {
                nombre: n.clone(),
                tipo: t
                    .and_then(crate::etabs_binario::tipo_de_material)
                    .map(String::from),
                propiedades: Vec::new(),
            })
            .collect();
        for s in &e.secciones_e {
            if s.nombre.starts_with('~') || m.secciones.iter().any(|x| x.nombre == s.nombre) {
                continue;
            }
            let (mut forma, mut forma_texto) =
                crate::etabs_binario::forma(s, es_hormigon(s.material));
            let mut aproximada = false;
            if !forma.valida()
                && let Some((f, u)) = crate::secciones::por_el_nombre(&s.nombre)
            {
                // Sin medidas en el archivo: las del nombre del perfil, aproximadas (en mm o en pulgadas, a las del
                // archivo).
                let a = m.unidades.a_metros;
                let de = if u == "in" { 0.0254 } else { 0.001 };
                forma = crate::csi_tablas::escalar(&f, if a > 0.0 { de / a } else { 1.0 });
                if forma_texto.is_empty() {
                    forma_texto = "Catalog".to_string();
                }
                aproximada = true;
            }
            let mut propiedades = Vec::new();
            if let Some(b) = &s.biblioteca {
                propiedades.push(("Library".to_string(), b.clone()));
            }
            m.secciones.push(Seccion {
                nombre: s.nombre.clone(),
                material: nombre_de_material(s.material),
                forma,
                forma_texto,
                aproximada,
                propiedades,
            });
        }
        for p in &e.propiedades_e {
            if p.nombre.starts_with('~') || m.secciones_de_area.iter().any(|x| x.nombre == p.nombre)
            {
                continue;
            }
            m.secciones_de_area.push(SeccionDeArea {
                nombre: p.nombre.clone(),
                material: nombre_de_material(p.material),
                espesor: p.espesor,
                tipo: p.tipo.map(|t| {
                    match t {
                        1 => "Slab",
                        2 => "Deck",
                        3 => "Wall",
                        _ => "Shell",
                    }
                    .to_string()
                }),
                propiedades: Vec::new(),
            });
        }
    }
    // Los ejes de la rejilla (ETABS), sin repetir.
    for (n, c) in &e.ejes_e {
        if !m.ejes.iter().any(|g| g.nombre == *n) {
            m.ejes.push(Eje {
                nombre: n.clone(),
                a: [c[0], c[1]],
                b: [c[2], c[3]],
            });
        }
    }
    for (k, n, clase) in [
        ("materiales", "MATERIALS", "definicion"),
        ("secciones", "FRAME SECTIONS", "definicion"),
        ("secciones de área", "AREA SECTIONS", "definicion"),
        ("diafragmas", "DIAPHRAGMS", "definicion"),
        ("patrones", "LOAD PATTERNS", "caso"),
        ("casos", "LOAD CASES", "caso"),
        ("combinaciones", "LOAD COMBINATIONS", "combinacion"),
    ] {
        if detallado && matches!(k, "materiales" | "secciones" | "secciones de área") {
            continue;
        }
        if let Some(v) = e.nombres.get(k)
            && !v.is_empty()
        {
            m.tablas.push(tabla(n, clase, v));
        }
    }
    if !detallado && let Some(v) = e.nombres.get("materiales") {
        m.materiales = v
            .iter()
            .map(|n| Material {
                nombre: n.clone(),
                tipo: None,
                propiedades: Vec::new(),
            })
            .collect();
    }
    if !m.pisos.is_empty() {
        let mut t = Tabla::nueva(
            "STORY DEFINITIONS",
            "definicion",
            &["Name", "Height", "Elevation"],
        );
        for (n, h, z) in pisos.iter().rev() {
            t.filas.push(vec![
                n.clone(),
                crate::texto::corto(*h),
                crate::texto::corto(*z),
            ]);
        }
        m.tablas.push(t);
    }

    // --- Los avisos.
    let con_secciones = m.barras.iter().filter(|b| b.seccion.is_some()).count();
    if con_secciones > 0 {
        m.avisos.push(format!(
            "Leído del binario de {}: nudos, barras con su sección, áreas con su espesor, pisos, ejes, apoyos y cargas; sin resultados ni lo que no se dibuja (diseño, combinaciones al detalle). Para todo, expórtalo a texto ({})",
            info.texto(),
            match m.formato {
                Formato::Etabs => ".e2k",
                _ => ".s2k",
            }
        ));
        let sin = m.barras.len() - con_secciones;
        if sin > 0 {
            m.avisos
                .push(format!("{sin} barras sin su sección (se dibujan finas)"));
        }
    } else {
        m.avisos.push(format!(
        "Vista rápida leída del binario de {}: nudos, barras y áreas en su sitio, sin secciones, cargas ni resultados. Para verlo completo, expórtalo a texto ({})",
        info.texto(),
        match m.formato {
            Formato::Etabs => ".e2k",
            Formato::Safe => ".f2k",
            Formato::CsiBridge => ".b2k",
            _ => ".s2k",
        }
    ));
    }
    let _ = sin_seccion;
    if deducidas {
        m.avisos
            .push("Las unidades de longitud se deducen de las alturas: compruébalas".into());
    }
    if sin > 0 {
        m.avisos.push(format!(
            "{sin} elementos del binario no se pudieron colocar: no se dibujan"
        ));
    }
    if por_tramo > 0 {
        m.avisos.push(format!(
            "{por_tramo} elementos se colocan por las coordenadas de sus tramos"
        ));
    }
    if m.formato == Formato::Etabs && m.apoyos.is_empty() {
        m.avisos
            .push("Los apoyos de ETABS no se leen del binario".into());
    }
    m
}

/// **La ficha de lo leído** de un binario sin nada que dibujar (un modelo vacío): sus pisos, materiales y secciones.
pub fn ficha(m: &ModeloEstructural) -> Vec<(String, String)> {
    let mut v = Vec::new();
    if !m.unidades.texto().is_empty() {
        v.push(("Unidades".to_string(), m.unidades.texto()));
    }
    if !m.pisos.is_empty() {
        v.push((
            "Pisos".to_string(),
            m.pisos
                .iter()
                .rev()
                .map(|p| p.nombre.clone())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }
    for t in &m.tablas {
        let que = match t.nombre.as_str() {
            "MATERIALS" => "Materiales",
            "FRAME SECTIONS" => "Secciones",
            "AREA SECTIONS" => "Secciones de área",
            "LOAD PATTERNS" => "Patrones de carga",
            "LOAD COMBINATIONS" => "Combinaciones",
            _ => continue,
        };
        let nombres: Vec<&str> = t
            .filas
            .iter()
            .filter_map(|f| f.first().map(String::as_str))
            .take(30)
            .collect();
        let mas = if t.filas.len() > 30 {
            format!(" (+{})", t.filas.len() - 30)
        } else {
            String::new()
        };
        v.push((que.to_string(), format!("{}{mas}", nombres.join(", "))));
    }
    v
}

/// Una losa si es horizontal; un muro si es vertical.
fn tipo_por_orientacion(p: &[[f64; 3]]) -> TipoArea {
    let mut n = [0.0f64; 3];
    for k in 0..p.len() {
        let (a, b) = (p[k], p[(k + 1) % p.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l <= 0.0 {
        return TipoArea::Area;
    }
    let z = (n[2] / l).abs();
    if z > 0.95 {
        TipoArea::Losa
    } else if z < 0.05 {
        TipoArea::Muro
    } else {
        TipoArea::Area
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Binarios sintéticos (para las pruebas: nunca archivos de nadie).

/// Escribe binarios de CSI inventados con la misma forma, para las pruebas.
pub mod sintetico {
    /// Un texto con su largo delante.
    pub fn cadena(v: &mut Vec<u8>, t: &str) {
        let mut n = t.len();
        loop {
            let c = (n & 0x7F) as u8;
            n >>= 7;
            if n == 0 {
                v.push(c);
                break;
            }
            v.push(c | 0x80);
        }
        v.extend_from_slice(t.as_bytes());
    }
    /// El principio de un registro: 01, la clase y su versión.
    pub fn registro(v: &mut Vec<u8>, clase: &str, version: u32) {
        v.push(1);
        v.push(clase.len() as u8);
        v.extend_from_slice(clase.as_bytes());
        v.extend(version.to_le_bytes());
    }
    pub fn guid(k: usize) -> String {
        format!("{:08x}-0000-4000-8000-{:012x}", k, k)
    }
    fn reales(v: &mut Vec<u8>, x: &[f64]) {
        for a in x {
            v.extend(a.to_le_bytes());
        }
    }
    fn indices(v: &mut Vec<u8>, ix: &[u32]) {
        v.push(1);
        v.extend((ix.len() as u32).to_le_bytes());
        for i in ix {
            v.extend(i.to_le_bytes());
        }
    }
    /// Un tramo `CurveData` con sus listas x[], y[], z[].
    pub fn tramo(v: &mut Vec<u8>, clase: &str, a: [f64; 3], b: [f64; 3]) {
        registro(v, clase, 1);
        v.extend([0u8; 22]);
        for k in 0..3 {
            v.push(1);
            v.extend(2u32.to_le_bytes());
            reales(v, &[a[k], b[k]]);
        }
        v.extend([0u8; 12]);
    }

    /// La cabecera, una miniatura de mentira y el modelo en gzip (sin comprimir: bloques guardados).
    pub fn archivo(programa: &str, version: &str, cuerpo: &[u8], por_trozos: bool) -> Vec<u8> {
        let mut f = Vec::new();
        for t in [programa, version, version] {
            let mut x = t.as_bytes().to_vec();
            x.resize(16, b' ');
            f.extend(x);
        }
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
        f.extend((png.len() as u32).to_le_bytes());
        f.extend(png);
        if por_trozos {
            f.extend(10u64.to_le_bytes());
            f.extend(51u64.to_le_bytes());
            for k in 0..10u64 {
                f.extend((k * 100).to_le_bytes());
            }
        }
        let mut d = Vec::new();
        for t in [programa, version, version] {
            let mut x = t.as_bytes().to_vec();
            x.resize(16, b' ');
            d.push(16);
            d.extend(x);
        }
        d.extend_from_slice(cuerpo);
        f.extend(crate::inflar::gzip_guardado(&d));
        f
    }

    /// **Un pórtico de SAP2000 inventado** (`nx × ny` vanos, `pisos` pisos): nudos, columnas, vigas, losas y apoyos.
    pub fn sap2000(nx: usize, ny: usize, pisos: usize, unidades: u32) -> Vec<u8> {
        let mut v = Vec::new();
        registro(&mut v, "S_ProjectStartUp", 1);
        v.extend(unidades.to_le_bytes());
        v.extend(3u32.to_le_bytes());
        registro(&mut v, "S_Material", 2);
        v.push(1);
        cadena(&mut v, "4000Psi");
        let id = |i: usize, j: usize, k: usize| (k * (ny + 1) + j) * (nx + 1) + i + 1;
        let mut n = 0;
        for k in 0..=pisos {
            for j in 0..=ny {
                for i in 0..=nx {
                    n += 1;
                    registro(&mut v, "S_POINTOBJECTS", 3);
                    cadena(&mut v, &n.to_string());
                    v.extend([0u8; 38]);
                    cadena(&mut v, &guid(n));
                    v.extend([0u8; 4]);
                    let p = [i as f64 * 6.0, j as f64 * 5.0, k as f64 * 3.0];
                    reales(&mut v, &p);
                    reales(&mut v, &p);
                    v.extend([0u8; 40]);
                }
            }
        }
        let linea = |v: &mut Vec<u8>, nombre: &str, a: usize, b: usize, k: usize| {
            registro(v, "S_LINEOBJECTS", 4);
            cadena(v, nombre);
            v.extend([0u8; 60]);
            cadena(v, &guid(100_000 + k));
            v.extend([0u8; 4]);
            indices(v, &[a as u32, b as u32]);
            v.extend([0u8; 30]);
            registro(v, "S_CurveData", 1);
            v.extend([0u8; 60]);
        };
        let mut nl = 0;
        for k in 0..pisos {
            for j in 0..=ny {
                for i in 0..=nx {
                    nl += 1;
                    linea(&mut v, &format!("C{nl}"), id(i, j, k), id(i, j, k + 1), nl);
                }
            }
            for j in 0..=ny {
                for i in 0..nx {
                    nl += 1;
                    linea(
                        &mut v,
                        &format!("B{nl}"),
                        id(i, j, k + 1),
                        id(i + 1, j, k + 1),
                        nl,
                    );
                }
            }
        }
        let mut na = 0;
        for j in 0..ny {
            for i in 0..nx {
                na += 1;
                registro(&mut v, "S_AREAOBJECTS", 6);
                cadena(&mut v, &format!("L{na}"));
                v.extend([0u8; 120]);
                cadena(&mut v, &guid(200_000 + na));
                v.extend([0u8; 4]);
                v.extend(4u32.to_le_bytes());
                let k = pisos;
                indices(
                    &mut v,
                    &[
                        id(i, j, k) as u32,
                        id(i + 1, j, k) as u32,
                        id(i + 1, j + 1, k) as u32,
                        id(i, j + 1, k) as u32,
                    ],
                );
            }
        }
        for j in 0..=ny {
            for i in 0..=nx {
                registro(&mut v, "TYRestraint", 1);
                v.push(1);
                v.extend((id(i, j, 0) as u32).to_le_bytes());
                v.push(1);
                v.extend(6u32.to_le_bytes());
                v.extend([1, 1, 1, 1, 1, 1]);
                v.extend(33u32.to_le_bytes());
            }
        }
        registro(&mut v, "LOADPATTERNARRAY", 3);
        cadena(&mut v, "DEAD");
        cadena(&mut v, &guid(9));
        archivo("SAP2000", "24.1.0", &v, false)
    }

    /// **Un edificio de ETABS inventado**: pisos, juntas, barras (con sus tramos) y losas, en el contenedor de 2019+.
    pub fn etabs(nx: usize, pisos: usize) -> Vec<u8> {
        let mut v = Vec::new();
        registro(&mut v, "ProjectStartup", 1);
        cadena(&mut v, &guid(1));
        for x in [4u32, 3, 2] {
            v.extend(x.to_le_bytes());
        }
        for k in (0..=pisos).rev() {
            registro(&mut v, "Story", 3);
            cadena(&mut v, &guid(10 + k));
            cadena(
                &mut v,
                &if k == 0 {
                    "Base".to_string()
                } else {
                    format!("Story{k}")
                },
            );
            v.extend(0u32.to_le_bytes());
            reales(
                &mut v,
                &[if k == 0 { 0.0 } else { 3000.0 }, k as f64 * 3000.0],
            );
        }
        registro(&mut v, "FrameSection", 14);
        cadena(&mut v, "C500x500");
        cadena(&mut v, &guid(3));
        let id = |i: usize, k: usize| k * (nx + 1) + i + 1;
        for k in 0..=pisos {
            for i in 0..=nx {
                registro(&mut v, "Joint", 8);
                cadena(&mut v, &id(i, k).to_string());
                for x in [1u32, 2, 1, 3, 7, 0] {
                    v.extend(x.to_le_bytes());
                }
                let p = [i as f64 * 6000.0, 0.0, k as f64 * 3000.0];
                reales(&mut v, &p);
                reales(&mut v, &p);
            }
        }
        let p = |i: usize, k: usize| [i as f64 * 6000.0, 0.0, k as f64 * 3000.0];
        let mut nb = 0;
        for k in 0..pisos {
            for i in 0..=nx {
                nb += 1;
                registro(&mut v, "Frame", 16);
                cadena(&mut v, &guid(1000 + nb));
                cadena(&mut v, &nb.to_string());
                for x in [1u32, 4, 1] {
                    v.extend(x.to_le_bytes());
                }
                indices(&mut v, &[id(i, k) as u32, id(i, k + 1) as u32]);
                tramo(&mut v, "CurveData", p(i, k), p(i, k + 1));
            }
            for i in 0..nx {
                nb += 1;
                registro(&mut v, "Frame", 16);
                cadena(&mut v, &guid(1000 + nb));
                cadena(&mut v, &nb.to_string());
                for x in [1u32, 4, 1] {
                    v.extend(x.to_le_bytes());
                }
                indices(&mut v, &[id(i, k + 1) as u32, id(i + 1, k + 1) as u32]);
                tramo(&mut v, "CurveData", p(i, k + 1), p(i + 1, k + 1));
            }
        }
        // Un muro en el primer vano: índices de sus cuatro juntas.
        registro(&mut v, "Shell", 29);
        cadena(&mut v, &guid(5000));
        cadena(&mut v, "W1");
        for x in [2u32, 2, 1, 4] {
            v.extend(x.to_le_bytes());
        }
        indices(
            &mut v,
            &[
                id(0, 0) as u32,
                id(1, 0) as u32,
                id(1, 1) as u32,
                id(0, 1) as u32,
            ],
        );
        archivo("ETABS", "22.50", &v, true)
    }

    /// **Un edificio de ETABS inventado con todo lo de cada cosa** (`nx` vanos de 6 m en X, uno de 5 m en Y y `pisos`
    /// pisos de 3 m, en N y mm): materiales con su tipo, secciones con su forma y medidas (columnas I de acero giradas
    /// 90°, vigas de hormigón rectangulares con el punto de inserción 8, arriostres tubo), una losa por piso con su
    /// espesor y una carga repartida, apoyos articulados en la base, una carga en un nudo y los ejes A, B… y 1, 2.
    pub fn etabs_completo(nx: usize, pisos: usize) -> Vec<u8> {
        use crate::etabs_binario::sintetico as s;
        let mut v = Vec::new();
        registro(&mut v, "ProjectStartup", 1);
        cadena(&mut v, &guid(1));
        for x in [4u32, 3, 2] {
            v.extend(x.to_le_bytes());
        }
        // Los pisos, el de arriba primero (su número en el archivo: 1 el de arriba).
        for k in (0..=pisos).rev() {
            registro(&mut v, "Story", 3);
            cadena(&mut v, &guid(10 + k));
            cadena(
                &mut v,
                &if k == 0 {
                    "Base".to_string()
                } else {
                    format!("Story{k}")
                },
            );
            v.extend(0u32.to_le_bytes());
            reales(
                &mut v,
                &[if k == 0 { 0.0 } else { 3000.0 }, k as f64 * 3000.0],
            );
        }
        let piso_n = |k: usize| (pisos - k + 1) as u32;
        // Los ejes: una letra por línea en X, un número por línea en Y.
        for i in 0..=nx {
            let x = i as f64 * 6000.0;
            let n = ((b'A' + i as u8) as char).to_string();
            s::eje(&mut v, &n, [x, -500.0], [x, 5500.0], i);
        }
        for j in 0..=1 {
            let y = j as f64 * 5000.0;
            s::eje(
                &mut v,
                &(j + 1).to_string(),
                [-500.0, y],
                [nx as f64 * 6000.0 + 500.0, y],
                100 + j,
            );
        }
        s::material(&mut v, "A992Fy50", 1, 1);
        s::material(&mut v, "C30", 2, 2);
        s::seccion(
            &mut v,
            "HE300B",
            1,
            1,
            [300.0, 300.0, 19.0, 11.0, 27.0, 11.0, 300.0, 19.0],
            1,
        );
        s::seccion(
            &mut v,
            "V30x60",
            2,
            8,
            [600.0, 300.0, 0.0, 0.0, 0.0, 0.0, 300.0, 0.0],
            2,
        );
        s::seccion(
            &mut v,
            "CHS168x8",
            1,
            7,
            [168.3, 168.3, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0],
            3,
        );
        s::propiedad_de_area(&mut v, "Losa20", 2, 1, 200.0, 1);
        for (k, n) in ["Dead", "Live"].iter().enumerate() {
            registro(&mut v, "LoadPattern", 4);
            cadena(&mut v, n);
            cadena(&mut v, &guid(60 + k));
            v.extend([0u8; 12]);
        }
        let id = |i: usize, j: usize, k: usize| (k * 2 + j) * (nx + 1) + i + 1;
        let p = |i: usize, j: usize, k: usize| {
            [i as f64 * 6000.0, j as f64 * 5000.0, k as f64 * 3000.0]
        };
        for k in 0..=pisos {
            for j in 0..=1 {
                for i in 0..=nx {
                    registro(&mut v, "Joint", 8);
                    cadena(&mut v, &id(i, j, k).to_string());
                    for x in [(j * (nx + 1) + i + 1) as u32, piso_n(k), 1, 3, 7, 0] {
                        v.extend(x.to_le_bytes());
                    }
                    reales(&mut v, &p(i, j, k));
                    reales(&mut v, &p(i, j, k));
                    v.extend([0u8; 40]);
                    if k == 0 {
                        s::apoyo(&mut v, [true, true, true, false, false, false]);
                    }
                    if k == pisos && i == 0 && j == 0 {
                        s::carga_de_nudo(&mut v, 2, [10_000.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
                    }
                }
            }
        }
        let mut nb = 0usize;
        let mut barra = |v: &mut Vec<u8>,
                         a: [usize; 3],
                         b: [usize; 3],
                         etiqueta: u32,
                         k: usize,
                         orientacion: u32,
                         seccion: u32,
                         angulo: f64,
                         cardinal: u32| {
            nb += 1;
            registro(v, "Frame", 16);
            cadena(v, &guid(1000 + nb));
            cadena(v, &(5000 + nb).to_string());
            for x in [etiqueta, piso_n(k), 1] {
                v.extend(x.to_le_bytes());
            }
            indices(
                v,
                &[id(a[0], a[1], a[2]) as u32, id(b[0], b[1], b[2]) as u32],
            );
            let (pa, pb) = (p(a[0], a[1], a[2]), p(b[0], b[1], b[2]));
            tramo(v, "CurveData", pa, pb);
            let l = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2) + (pb[2] - pa[2]).powi(2))
                .sqrt();
            s::cola_de_barra(v, orientacion, angulo, l, seccion, cardinal);
        };
        for k in 1..=pisos {
            let mut c = 0;
            for j in 0..=1 {
                for i in 0..=nx {
                    c += 1;
                    barra(&mut v, [i, j, k - 1], [i, j, k], c, k, 1, 1, 90.0, 10);
                }
            }
            let mut b = 0;
            for j in 0..=1 {
                for i in 0..nx {
                    b += 1;
                    barra(&mut v, [i, j, k], [i + 1, j, k], b, k, 2, 2, 0.0, 8);
                }
            }
            for i in 0..=nx {
                b += 1;
                barra(&mut v, [i, 0, k], [i, 1, k], b, k, 2, 2, 0.0, 8);
            }
            barra(&mut v, [0, 0, k - 1], [1, 0, k], 1, k, 3, 3, 0.0, 10);
        }
        for k in 1..=pisos {
            registro(&mut v, "Shell", 29);
            cadena(&mut v, &guid(5000 + k));
            cadena(&mut v, &(9000 + k).to_string());
            for x in [1u32, piso_n(k), 1, 4] {
                v.extend(x.to_le_bytes());
            }
            let esquinas = [[0, 0], [nx, 0], [nx, 1], [0, 1]];
            indices(&mut v, &esquinas.map(|[i, j]| id(i, j, k) as u32));
            let pts: Vec<[f64; 3]> = esquinas.iter().map(|&[i, j]| p(i, j, k)).collect();
            for q in 0..4 {
                tramo(&mut v, "CurveData", pts[q], pts[(q + 1) % 4]);
            }
            s::cola_de_area(&mut v, &pts, 1);
            s::carga_de_area(&mut v, 2, 6, -0.002);
        }
        archivo("ETABS", "21.20", &v, true)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_y_textos() {
        let mut v = Vec::new();
        sintetico::cadena(&mut v, &sintetico::guid(7));
        sintetico::cadena(&mut v, "Story1");
        assert_eq!(nombre(&v).unwrap().0, "Story1");
        let mut w = vec![1u8];
        sintetico::cadena(&mut w, "A992Fy50");
        assert_eq!(nombre(&w).unwrap().0, "A992Fy50");
        let mut x = Vec::new();
        sintetico::cadena(&mut x, "1");
        assert_eq!(nombre(&x).unwrap().0, "1");
        assert!(nombre(&[0, 0, 0]).is_none());
        let largo = "x".repeat(200);
        let mut y = Vec::new();
        sintetico::cadena(&mut y, &largo);
        assert_eq!(cadena(&y, 0).unwrap().0.len(), 200);
    }

    #[test]
    fn unidades_por_alturas() {
        assert_eq!(longitud_por_alturas(&[3.0, 3.5]), Some("m"));
        assert_eq!(longitud_por_alturas(&[300.0, 360.0]), Some("cm"));
        assert_eq!(longitud_por_alturas(&[3000.0]), Some("mm"));
        assert_eq!(longitud_por_alturas(&[144.0]), Some("in"));
        assert_eq!(longitud_por_alturas(&[12.0]), Some("ft"));
        assert_eq!(longitud_por_alturas(&[]), None);
    }
}
