//! **Las tablas de texto de CSI**: SAP2000 (`.s2k`, `.$2k`), SAFE (`.f2k`), CSiBridge (`.b2k`, `.$br`) y lo que
//! ETABS exporta como tablas. El archivo es una sucesión de tablas:
//!
//! ```text
//! TABLE:  "JOINT COORDINATES"
//!    Joint=1   CoordSys=GLOBAL   CoordType=Cartesian   XorR=0   Y=0   Z=0
//!    ...
//! TABLE:  "CONNECTIVITY - FRAME"
//!    Frame=1   JointI=1   JointJ=2   IsCurved=No
//! END TABLE DATA
//! ```
//!
//! Cada renglón son pares `clave=valor` (la clave o el valor entre comillas si llevan espacios); un renglón que
//! acaba en ` _` sigue en el siguiente. Los nombres de las tablas y de sus columnas cambian de un programa y de
//! una versión a otra (`Joint` o `UniqueName`, `XorR` o `GlobalX`), así que cada cosa se busca por varios nombres.

use std::collections::HashMap;

use crate::modelo::*;
use crate::secciones;
use crate::texto::{numero, pares, si};
use crate::unidades::Unidades;

/// Una tabla tal cual: su nombre (en mayúsculas) y sus renglones de pares.
#[derive(Debug, Clone)]
pub struct TablaCruda {
    pub nombre: String,
    pub filas: Vec<Vec<(String, String)>>,
}

/// Lo más que se guarda de una tabla de resultados (para no llenar la memoria con un modelo grande).
const FILAS_POR_TABLA: usize = 50_000;

/// Lo más que se guarda de una tabla de la geometría (nudos, conectividades, asignaciones): esas no se recortan
/// (recortarlas dejaría el modelo a medias), solo se acotan contra un archivo malicioso.
const FILAS_DE_GEOMETRIA: usize = 20_000_000;

/// Si una tabla es de la geometría del modelo (no se recorta como las de resultados).
fn es_de_geometria(nombre: &str) -> bool {
    !nombre.contains("RESULT")
        && (nombre.contains("COORDINATES")
            || nombre.contains("CONNECTIVITY")
            || nombre.starts_with("OBJECT GEOMETRY")
            || nombre.contains("ASSIGN")
            || nombre.contains("SECTION")
            || nombre.contains("PROPERT")
            || nombre.starts_with("STORY")
            || nombre.starts_with("GRID"))
}

/// Si el texto parece un archivo de tablas de CSI (lo mira en sus primeros renglones).
pub fn parece(texto: &str) -> bool {
    texto
        .lines()
        .take(400)
        .any(|l| l.trim_start().to_ascii_uppercase().starts_with("TABLE:"))
}

/// Parte el texto en tablas.
pub fn tablas(texto: &str) -> Vec<TablaCruda> {
    // Primero, en orden, los renglones de cada tabla (juntando los que siguen en el siguiente con « _»), sin copiar
    // los que no siguen; luego sus pares, en varios hilos si son muchos: cada renglón va por su lado.
    let empieza = |s: &str, p: &str| {
        s.len() >= p.len() && s.as_bytes()[..p.len()].eq_ignore_ascii_case(p.as_bytes())
    };
    let mut v: Vec<(String, Vec<std::borrow::Cow<str>>, usize)> = Vec::new();
    let mut pendiente = String::new();
    for linea in texto.lines() {
        let t = linea.trim_end();
        let sin = t.trim_start();
        if sin.is_empty() {
            continue;
        }
        if empieza(sin, "TABLE:") {
            pendiente.clear();
            let nombre = sin[6..]
                .trim()
                .trim_matches('"')
                .trim()
                .to_ascii_uppercase();
            let tope = if es_de_geometria(&nombre) {
                FILAS_DE_GEOMETRIA
            } else {
                FILAS_POR_TABLA
            };
            v.push((nombre, Vec::new(), tope));
            continue;
        }
        if empieza(sin, "END TABLE DATA") {
            break;
        }
        let Some(tabla) = v.last_mut() else { continue };
        // Continúa en el renglón siguiente.
        if let Some(r) = t.strip_suffix(" _").or_else(|| (t == "_").then_some("")) {
            pendiente.push_str(r);
            pendiente.push(' ');
            continue;
        }
        if tabla.1.len() >= tabla.2 {
            pendiente.clear();
            continue;
        }
        if pendiente.is_empty() {
            tabla.1.push(std::borrow::Cow::Borrowed(t));
        } else {
            pendiente.push_str(t);
            tabla
                .1
                .push(std::borrow::Cow::Owned(std::mem::take(&mut pendiente)));
        }
    }
    v.into_iter()
        .map(|(nombre, renglones, _)| TablaCruda {
            nombre,
            filas: pares_en_paralelo(&renglones),
        })
        .collect()
}

/// Los pares de muchos renglones, en varios hilos si son bastantes (en su orden; los que no tienen pares, fuera).
fn pares_en_paralelo(r: &[std::borrow::Cow<str>]) -> Vec<Vec<(String, String)>> {
    let hilos = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8);
    let uno = |c: &[std::borrow::Cow<str>]| {
        c.iter()
            .map(|x| pares(x))
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
    };
    if hilos <= 1 || r.len() < 20_000 {
        return uno(r);
    }
    let trozo = r.len().div_ceil(hilos);
    std::thread::scope(|s| {
        let tareas: Vec<_> = r
            .chunks(trozo)
            .map(|c| (c, s.spawn(move || uno(c))))
            .collect();
        let mut v = Vec::with_capacity(r.len());
        for (c, h) in tareas {
            match h.join() {
                Ok(p) => v.extend(p),
                Err(_) => v.extend(uno(c)),
            }
        }
        v
    })
}

/// Un renglón con sus pares buscables por varios nombres (sin distinguir mayúsculas ni espacios).
struct Fila<'a>(&'a [(String, String)]);

fn normal(k: &str) -> String {
    k.chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// El puesto de un nudo de un área por su clave (`Joint3`, `UniquePt3`, `Point3`, `Pt3`, `Unique Pt 3` → 3), sin
/// copiar nada.
fn puesto_de_nudo(k: &str) -> Option<usize> {
    let mut buf = [0u8; 24];
    let mut n = 0;
    for b in k.bytes() {
        if b == b' ' || b == b'_' {
            continue;
        }
        if n == buf.len() || !b.is_ascii() {
            return None;
        }
        buf[n] = b.to_ascii_lowercase();
        n += 1;
    }
    let c = &buf[..n];
    let num = [&b"joint"[..], b"uniquept", b"point", b"pt"]
        .iter()
        .find_map(|p| c.strip_prefix(*p))?;
    if num.is_empty() || num.len() > 2 || !num.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let k = num.iter().fold(0usize, |a, d| a * 10 + (d - b'0') as usize);
    (1..=64).contains(&k).then_some(k)
}

/// Si dos claves son la misma sin mirar mayúsculas, espacios ni `_` (sin copiar nada: se llama millones de veces).
fn misma_clave(a: &str, b: &str) -> bool {
    // Lo de casi siempre, sin recorrerlas: la primera letra distinta, o las dos iguales sin más.
    let primera = |s: &str| {
        s.bytes()
            .find(|c| *c != b' ' && *c != b'_')
            .map(|c| c.to_ascii_lowercase())
    };
    if let (Some(x), Some(y)) = (primera(a), primera(b))
        && x < 0x80
        && y < 0x80
        && x != y
    {
        return false;
    }
    if a.len() == b.len() && a.eq_ignore_ascii_case(b) {
        return true;
    }
    let simple = |s: &str| s.bytes().all(|c| c.is_ascii_alphanumeric());
    if simple(a) && simple(b) {
        return false;
    }
    let fuera = |c: &char| !c.is_whitespace() && *c != '_';
    let mut x = a.chars().filter(fuera);
    let mut y = b.chars().filter(fuera);
    loop {
        match (x.next(), y.next()) {
            (None, None) => return true,
            (Some(p), Some(q)) => {
                if p != q && !p.to_lowercase().eq(q.to_lowercase()) {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

impl Fila<'_> {
    fn t(&self, claves: &[&str]) -> Option<&str> {
        for c in claves {
            if let Some((_, v)) = self.0.iter().find(|(k, _)| misma_clave(k, c)) {
                return Some(v.as_str());
            }
        }
        None
    }
    fn n(&self, claves: &[&str]) -> Option<f64> {
        self.t(claves).and_then(numero)
    }
}

const NOMBRE_DE_NUDO: &[&str] = &[
    "Joint",
    "UniqueName",
    "Unique Name",
    "Point",
    "PointName",
    "Name",
    "Label",
];
const NUDO_I: &[&str] = &[
    "JointI",
    "UniquePtI",
    "Unique Pt I",
    "PointI",
    "Point I",
    "JtI",
    "IJoint",
];
const NUDO_J: &[&str] = &[
    "JointJ",
    "UniquePtJ",
    "Unique Pt J",
    "PointJ",
    "Point J",
    "JtJ",
    "JJoint",
];

/// Un sistema de coordenadas: origen y giros (en grados, sobre Z, luego Y, luego X).
#[derive(Clone, Copy)]
struct Sistema {
    o: [f64; 3],
    m: [[f64; 3]; 3],
}

impl Sistema {
    fn global() -> Sistema {
        Sistema {
            o: [0.0; 3],
            m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }
    fn de(o: [f64; 3], z: f64, y: f64, x: f64) -> Sistema {
        let (z, y, x) = (z.to_radians(), y.to_radians(), x.to_radians());
        let rz = [
            [z.cos(), -z.sin(), 0.0],
            [z.sin(), z.cos(), 0.0],
            [0.0, 0.0, 1.0],
        ];
        let ry = [
            [y.cos(), 0.0, y.sin()],
            [0.0, 1.0, 0.0],
            [-y.sin(), 0.0, y.cos()],
        ];
        let rx = [
            [1.0, 0.0, 0.0],
            [0.0, x.cos(), -x.sin()],
            [0.0, x.sin(), x.cos()],
        ];
        Sistema {
            o,
            m: mul(mul(rz, ry), rx),
        }
    }
    fn a_global(&self, p: [f64; 3]) -> [f64; 3] {
        let m = &self.m;
        [
            self.o[0] + m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2],
            self.o[1] + m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2],
            self.o[2] + m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2],
        ]
    }
}

fn mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    r
}

/// El formato por el programa que dice el archivo (o por su extensión, si no lo dice).
fn formato_de(programa: Option<&str>, extension: &str) -> Formato {
    let p = programa.unwrap_or("").to_ascii_lowercase();
    if p.contains("safe") {
        Formato::Safe
    } else if p.contains("etabs") {
        Formato::EtabsTablas
    } else if p.contains("bridge") {
        Formato::CsiBridge
    } else if p.contains("sap") {
        Formato::Sap2000
    } else {
        match extension {
            "f2k" | "$sf" => Formato::Safe,
            "b2k" | "$br" => Formato::CsiBridge,
            _ => Formato::Sap2000,
        }
    }
}

/// **Lee un archivo de tablas de CSI.** `extension` (sin el punto, en minúsculas) solo decide el programa si el
/// archivo no lo dice.
pub fn leer(texto: &str, extension: &str) -> ModeloEstructural {
    let ts = tablas(texto);
    let por_nombre = |n: &'static str| ts.iter().filter(move |t| t.nombre == n);
    let buscar = |pred: &dyn Fn(&str) -> bool| {
        ts.iter()
            .filter(move |t| pred(&t.nombre))
            .collect::<Vec<_>>()
    };

    // --- El programa, su versión y las unidades.
    let mut programa = None;
    let mut unidades = Unidades::desconocidas();
    for t in por_nombre("PROGRAM CONTROL") {
        if let Some(f) = t.filas.first() {
            let f = Fila(f);
            let nombre = f
                .t(&["ProgramName", "Program Name"])
                .unwrap_or("")
                .trim()
                .to_string();
            let version = f.t(&["Version"]).unwrap_or("").trim().to_string();
            if !nombre.is_empty() {
                programa = Some(format!("{nombre} {version}").trim().to_string());
            }
            if let Some(u) = f.t(&["CurrUnits", "Current Units", "Units"]) {
                unidades = Unidades::de_texto(u);
            }
        }
    }
    let mut m = ModeloEstructural::nuevo(formato_de(programa.as_deref(), extension));
    m.programa = programa;
    m.unidades = unidades;
    if !m.unidades.declaradas {
        m.avisos
            .push("El archivo no dice sus unidades: se toman metros".into());
    }
    for t in buscar(&|n| n == "PROJECT INFORMATION") {
        for f in &t.filas {
            let f = Fila(f);
            if let (Some(i), Some(d)) = (f.t(&["Item"]), f.t(&["Data"]))
                && matches!(
                    i.to_ascii_lowercase().as_str(),
                    "project name" | "model name" | "project" | "title"
                )
                && !d.trim().is_empty()
            {
                m.titulo = Some(d.trim().to_string());
            }
        }
    }

    // --- Los sistemas de coordenadas.
    let mut sistemas: HashMap<String, Sistema> = HashMap::new();
    for t in buscar(&|n| n == "COORDINATE SYSTEMS") {
        for f in &t.filas {
            let f = Fila(f);
            if let Some(n) = f.t(&["Name", "CoordSys"]) {
                let o = [
                    f.n(&["X"]).unwrap_or(0.0),
                    f.n(&["Y"]).unwrap_or(0.0),
                    f.n(&["Z"]).unwrap_or(0.0),
                ];
                sistemas.insert(
                    n.to_ascii_uppercase(),
                    Sistema::de(
                        o,
                        f.n(&["AboutZ"]).unwrap_or(0.0),
                        f.n(&["AboutY"]).unwrap_or(0.0),
                        f.n(&["AboutX"]).unwrap_or(0.0),
                    ),
                );
            }
        }
    }

    // --- Los pisos (ETABS como tablas).
    let mut piso_de: HashMap<String, usize> = HashMap::new();
    for t in buscar(&|n| n.starts_with("STORY DEFINITIONS") || n == "STORY DATA") {
        let mut v: Vec<(String, Option<f64>, Option<f64>)> = t
            .filas
            .iter()
            .filter_map(|f| {
                let f = Fila(f);
                Some((
                    f.t(&["Story", "Name", "Tower"])?.to_string(),
                    f.n(&["Elevation", "Elev"]),
                    f.n(&["Height"]),
                ))
            })
            .collect();
        if v.iter().any(|x| x.1.is_some()) {
            v.sort_by(|a, b| a.1.unwrap_or(0.0).total_cmp(&b.1.unwrap_or(0.0)));
            for (n, e, _) in v {
                m.pisos.push(Piso {
                    nombre: n,
                    cota: e.unwrap_or(0.0),
                    deducido: false,
                });
            }
        } else if v.iter().any(|x| x.2.is_some()) {
            // De arriba abajo con sus alturas: se acumulan desde abajo.
            let mut cota = 0.0;
            let mut sube: Vec<(String, f64)> = Vec::new();
            for (n, _, h) in v.into_iter().rev() {
                cota += h.unwrap_or(0.0);
                sube.push((n, cota));
            }
            m.pisos.push(Piso {
                nombre: "Base".into(),
                cota: 0.0,
                deducido: false,
            });
            for (n, c) in sube {
                m.pisos.push(Piso {
                    nombre: n,
                    cota: c,
                    deducido: false,
                });
            }
        }
    }
    for (k, p) in m.pisos.iter().enumerate() {
        piso_de.insert(p.nombre.to_ascii_uppercase(), k);
    }

    // --- Los nudos.
    let mut nudo_de: HashMap<String, usize> = HashMap::new();
    let mut avisado_esferico = false;
    let es_de_nudos = |n: &str| {
        n == "JOINT COORDINATES"
            || n == "POINT OBJECT CONNECTIVITY"
            || n == "POINT COORDINATES"
            || n == "OBJECT GEOMETRY - POINT COORDINATES"
            || n == "POINT CONNECTIVITY"
    };
    for t in buscar(&|n| es_de_nudos(n)) {
        for f in &t.filas {
            let f = Fila(f);
            let Some(nombre) = f.t(NOMBRE_DE_NUDO) else {
                continue;
            };
            let p = if let (Some(x), Some(y), Some(z)) =
                (f.n(&["GlobalX"]), f.n(&["GlobalY"]), f.n(&["GlobalZ"]))
            {
                [x, y, z]
            } else {
                let tipo = f
                    .t(&["CoordType"])
                    .unwrap_or("Cartesian")
                    .to_ascii_lowercase();
                let a = f.n(&["XorR", "X"]).unwrap_or(0.0);
                let local = if tipo.starts_with("cyl") {
                    let th = f.n(&["T", "Theta", "Y"]).unwrap_or(0.0).to_radians();
                    [a * th.cos(), a * th.sin(), f.n(&["Z"]).unwrap_or(0.0)]
                } else if tipo.starts_with("sph") {
                    if !avisado_esferico {
                        m.avisos.push(
                            "Hay nudos en coordenadas esféricas: se colocan como cartesianas"
                                .into(),
                        );
                        avisado_esferico = true;
                    }
                    [
                        a,
                        f.n(&["Y", "B"]).unwrap_or(0.0),
                        f.n(&["Z", "A"]).unwrap_or(0.0),
                    ]
                } else {
                    [a, f.n(&["Y"]).unwrap_or(0.0), f.n(&["Z"]).unwrap_or(0.0)]
                };
                let s = f
                    .t(&["CoordSys"])
                    .map(|s| s.to_ascii_uppercase())
                    .and_then(|s| sistemas.get(&s).copied())
                    .unwrap_or(Sistema::global());
                s.a_global(local)
            };
            if p.iter().any(|x| !x.is_finite()) {
                continue;
            }
            let piso = f
                .t(&["Story"])
                .and_then(|s| piso_de.get(&s.to_ascii_uppercase()).copied());
            let clave = nombre.to_string();
            if nudo_de.contains_key(&clave) {
                continue;
            }
            nudo_de.insert(clave, m.nudos.len());
            m.nudos.push(Nudo {
                nombre: nombre.to_string(),
                p,
                piso,
            });
        }
    }

    // --- Las barras, las áreas y los sólidos (de las tablas de conectividad).
    // Los nombres solo son únicos dentro de cada clase de objeto (el frame «1» y el link «1»): 0 barras, 1 enlaces,
    // 2 cables, 3 tendones.
    let mut barra_de: HashMap<(u8, String), usize> = HashMap::new();
    let mut area_de: HashMap<String, usize> = HashMap::new();
    let mut faltan = 0usize;
    let es_de_objetos_safe = |n: &str| {
        n.starts_with("OBJECT GEOMETRY") && (n.contains("- LINES") || n.contains("- AREAS"))
    };
    for t in buscar(&|n| (n.contains("CONNECTIVITY") || es_de_objetos_safe(n)) && !es_de_nudos(n)) {
        let n = t.nombre.as_str();
        let (tipo_barra, del_archivo) = if n.contains("BEAM") {
            (TipoBarra::Viga, true)
        } else if n.contains("COLUMN") {
            (TipoBarra::Columna, true)
        } else if n.contains("BRACE") {
            (TipoBarra::Arriostre, true)
        } else if n.contains("LINK") {
            (TipoBarra::Enlace, true)
        } else if n.contains("CABLE") {
            (TipoBarra::Cable, true)
        } else if n.contains("TENDON") {
            (TipoBarra::Tendon, true)
        } else {
            (TipoBarra::Barra, false)
        };
        let tipo_area = if n.contains("FLOOR") || n.contains("SLAB") {
            (TipoArea::Losa, true)
        } else if n.contains("WALL") {
            (TipoArea::Muro, true)
        } else if n.contains("RAMP") {
            (TipoArea::Rampa, true)
        } else {
            (TipoArea::Area, false)
        };
        let es_solido = n.contains("SOLID");
        let clase: u8 = match tipo_barra {
            TipoBarra::Enlace => 1,
            TipoBarra::Cable => 2,
            TipoBarra::Tendon => 3,
            _ => 0,
        };
        // En las tablas de objetos de ETABS y SAFE, «Area» es la superficie: el nombre es «UniqueName».
        let de_objetos = n.contains("OBJECT CONNECTIVITY");
        let claves_de_nombre: &[&str] = if de_objetos {
            &["UniqueName", "Unique Name", "Label", "Name"]
        } else {
            &[
                "Frame",
                "Area",
                "Line",
                "Solid",
                "Link",
                "Cable",
                "Tendon",
                "UniqueName",
                "Unique Name",
                "Name",
                "Label",
            ]
        };
        for f in &t.filas {
            let fila = Fila(f);
            let nombre = fila.t(claves_de_nombre).unwrap_or("").to_string();
            let piso = fila
                .t(&["Story"])
                .and_then(|s| piso_de.get(&s.to_ascii_uppercase()).copied());
            if let (Some(a), Some(b)) = (fila.t(NUDO_I), fila.t(NUDO_J)) {
                match (nudo_de.get(a), nudo_de.get(b)) {
                    (Some(&i), Some(&j)) if i != j => {
                        barra_de.insert((clase, nombre.clone()), m.barras.len());
                        m.barras.push(Barra {
                            nombre,
                            i,
                            j,
                            tipo: tipo_barra,
                            tipo_del_archivo: del_archivo,
                            seccion: None,
                            material: None,
                            piso,
                            angulo: 0.0,
                            punto_cardinal: 10,
                        });
                    }
                    (Some(_), Some(_)) => {}
                    _ => faltan += 1,
                }
                continue;
            }
            // Joint1, Joint2… (o UniquePt1…): un área o un sólido.
            // Se miran los pares una vez (sin escribir las 64 × 5 claves posibles): su número dice su puesto.
            let mut por_puesto: [Option<&str>; 64] = [None; 64];
            for (k, v) in f.iter() {
                if let Some(k) = puesto_de_nudo(k)
                    && por_puesto[k - 1].is_none()
                {
                    por_puesto[k - 1] = Some(v.as_str());
                }
            }
            let mut nudos = Vec::new();
            let mut roto = false;
            for nn in por_puesto.iter().map_while(|x| *x) {
                match nudo_de.get(nn) {
                    Some(&i) => nudos.push(i),
                    None => roto = true,
                }
            }
            if roto {
                faltan += 1;
                continue;
            }
            if es_solido && nudos.len() == 8 {
                m.solidos.push(Solido { nombre, nudos });
            } else if nudos.len() >= 3 {
                nudos.dedup();
                if nudos.len() >= 3 {
                    area_de.insert(nombre.clone(), m.areas.len());
                    m.areas.push(Area {
                        nombre,
                        nudos,
                        tipo: tipo_area.0,
                        tipo_del_archivo: tipo_area.1,
                        seccion: None,
                        piso,
                        espesor: None,
                    });
                }
            }
        }
    }
    if faltan > 0 {
        m.avisos.push(format!(
            "{faltan} elementos nombran nudos que no están en el archivo: no se dibujan"
        ));
    }

    // --- Los materiales.
    for t in buscar(&|n| n.starts_with("MATERIAL PROPERTIES") && n.contains("GENERAL")) {
        for f in &t.filas {
            let fila = Fila(f);
            if let Some(n) = fila.t(&["Material", "Name"]) {
                if m.material(n).is_none() {
                    m.materiales.push(Material {
                        nombre: n.into(),
                        tipo: fila
                            .t(&["Type", "MatType", "Material Type"])
                            .map(Into::into),
                        propiedades: resto(f, &["Material", "Name", "GUID", "Notes", "Color"]),
                    });
                }
            }
        }
    }
    for t in buscar(&|n| {
        n.starts_with("MATERIAL PROPERTIES")
            && !n.contains("GENERAL")
            && (n.contains("BASIC") || n.contains("DATA"))
    }) {
        for f in &t.filas {
            let fila = Fila(f);
            if let Some(n) = fila.t(&["Material", "Name"])
                && let Some(mat) = m
                    .materiales
                    .iter_mut()
                    .find(|x| x.nombre.eq_ignore_ascii_case(n))
            {
                for (k, v) in resto(f, &["Material", "Name", "GUID", "Notes", "Color"]) {
                    if !mat.propiedades.iter().any(|(a, _)| *a == k) {
                        mat.propiedades.push((k, v));
                    }
                }
            }
        }
    }

    // --- Las secciones de barra.
    for t in buscar(&|n| {
        n.starts_with("FRAME SECTION PROPERT")
            && !n.contains("ASSIGN")
            && (n.contains("GENERAL") || n.contains("DEFINITION") || n.contains("SUMMARY"))
    }) {
        let forma_de_tabla = t.nombre.rsplit(" - ").next().unwrap_or("").to_string();
        for f in &t.filas {
            let fila = Fila(f);
            let Some(nombre) = fila.t(&["SectionName", "Name", "Section"]) else {
                continue;
            };
            if m.seccion(nombre).is_some() {
                continue;
            }
            let forma_texto = fila
                .t(&["Shape"])
                .map(str::to_string)
                .unwrap_or_else(|| forma_de_tabla.clone());
            let g = |c: &[&str]| fila.n(c).unwrap_or(0.0);
            let h = g(&["t3", "Depth", "D", "Diameter", "Total Depth"]);
            let b = g(&["t2", "Width", "B", "Flange Width", "Top Flange Width"]);
            let tf = g(&["tf", "Flange Thickness", "Top Flange Thickness"]);
            let tw = g(&["tw", "Web Thickness", "Wall Thickness"]);
            let bb = g(&["t2b", "Bottom Flange Width"]);
            let tfb = g(&["tfb", "Bottom Flange Thickness"]);
            let mut forma = secciones::de_csi(&forma_texto, h, b, tf, tw, bb, tfb);
            let mut aproximada = false;
            if !forma.valida() {
                let catalogo = fila.t(&["SectInFile", "Section In File"]).unwrap_or(nombre);
                if let Some(f) = aproximar(catalogo, &m.unidades) {
                    forma = f;
                    aproximada = true;
                }
            }
            m.secciones.push(Seccion {
                nombre: nombre.into(),
                material: fila.t(&["Material"]).map(Into::into),
                forma,
                forma_texto,
                aproximada,
                propiedades: resto(
                    f,
                    &[
                        "SectionName",
                        "Name",
                        "Material",
                        "Shape",
                        "GUID",
                        "Notes",
                        "Color",
                        "FileName",
                        "FromFile",
                    ],
                ),
            });
        }
    }

    // --- Las de SAFE: «BEAM PROPERTIES 02 - RECTANGULAR BEAM» (Depth, WidthTop), «COLUMN PROPERTIES 02 -
    // RECTANGULAR» (SecDim2, SecDim3), «COLUMN PROPERTIES 03 - CIRCULAR» (Diameter).
    for t in buscar(&|n| {
        (n.starts_with("BEAM PROPERTIES") || n.starts_with("COLUMN PROPERTIES"))
            && !n.contains("GENERAL")
            && !n.contains("DESIGN")
    }) {
        let circular = t.nombre.contains("CIRC");
        for f in &t.filas {
            let fila = Fila(f);
            let Some(nombre) = fila.t(&["Beam", "Column", "Name"]) else {
                continue;
            };
            if m.seccion(nombre).is_some() {
                continue;
            }
            let g = |c: &[&str]| fila.n(c).unwrap_or(0.0);
            let (forma_texto, forma) = if circular {
                let d = g(&["Diameter", "SecDim3", "SecDim2"]);
                (
                    "Circular",
                    secciones::de_csi("Circle", d, d, 0.0, 0.0, 0.0, 0.0),
                )
            } else {
                let h = g(&["Depth", "SecDim3"]);
                let b = g(&["WidthTop", "Width", "SecDim2"]);
                (
                    "Rectangular",
                    secciones::de_csi("Rectangular", h, b, 0.0, 0.0, 0.0, 0.0),
                )
            };
            m.secciones.push(Seccion {
                nombre: nombre.into(),
                material: fila.t(&["MatProp", "Material"]).map(Into::into),
                forma,
                forma_texto: forma_texto.into(),
                aproximada: false,
                propiedades: resto(f, &["Beam", "Column", "MatProp", "GUID", "Notes", "Color"]),
            });
        }
    }

    // --- Las secciones de área.
    for t in buscar(&|n| {
        (n.starts_with("AREA SECTION PROPERT")
            || n.contains("SLAB PROPERTY DEFINITIONS")
            || n.contains("WALL PROPERTY DEFINITIONS")
            || n.contains("SHELL SECTION")
            // SAFE: «SLAB PROPERTIES 01 - GENERAL», «… 02 - SOLID SLABS», «WALL PROPERTIES».
            || n.starts_with("SLAB PROPERTIES")
            || n == "WALL PROPERTIES")
            && !n.contains("ASSIGN")
    }) {
        let es_muro = t.nombre.contains("WALL");
        for f in &t.filas {
            let fila = Fila(f);
            let Some(nombre) = fila.t(&["Section", "Name", "SectionName", "Slab", "Wall"]) else {
                continue;
            };
            let tipo = fila
                .t(&["Property Type", "AreaType", "Type", "Modeling Type"])
                .map(str::to_string)
                .or_else(|| es_muro.then(|| "Wall".to_string()));
            let material = fila
                .t(&["Material", "Concrete Material", "Slab Material", "MatProp"])
                .map(String::from);
            let espesor = fila
                .n(&[
                    "Thickness",
                    "Thick",
                    "Slab Thickness",
                    "Wall Thickness",
                    "Membrane Thickness",
                ])
                .filter(|x| *x > 0.0);
            // La misma sección en otra tabla (el resumen de SAFE y luego la de losas): se completa.
            if let Some(s) = m
                .secciones_de_area
                .iter_mut()
                .find(|s| s.nombre.eq_ignore_ascii_case(nombre))
            {
                s.espesor = s.espesor.or(espesor);
                s.material = s.material.take().or(material);
                s.tipo = s.tipo.take().or(tipo);
                continue;
            }
            m.secciones_de_area.push(SeccionDeArea {
                nombre: nombre.into(),
                material,
                espesor,
                tipo,
                propiedades: resto(
                    f,
                    &["Section", "Name", "Material", "GUID", "Notes", "Color"],
                ),
            });
        }
    }

    // --- Las asignaciones a las barras: sección, giro, punto de inserción.
    for t in buscar(&|n| {
        (n.starts_with("FRAME")
            || n.starts_with("BEAM")
            || n.starts_with("COLUMN")
            || n.starts_with("BRACE"))
            && n.contains("ASSIGN")
    }) {
        let n = t.nombre.as_str();
        for f in &t.filas {
            let fila = Fila(f);
            let Some(&k) = fila
                .t(&["Frame", "Line", "UniqueName", "Unique Name", "Label"])
                .and_then(|x| barra_de.get(&(0, x.to_string())))
            else {
                continue;
            };
            let b = &mut m.barras[k];
            if n.contains("PROPERTY ASSIGN") && !n.starts_with("FRAME") {
                // SAFE: la tabla dice qué es la línea y su sección.
                if let Some(s) = fila.t(&["ColProp", "BeamProp", "BraceProp", "Property"]) {
                    b.seccion = Some(s.into());
                }
                let (tipo, del_archivo) = if n.starts_with("COLUMN") {
                    (TipoBarra::Columna, true)
                } else if n.starts_with("BEAM") {
                    (TipoBarra::Viga, true)
                } else {
                    (TipoBarra::Arriostre, true)
                };
                b.tipo = tipo;
                b.tipo_del_archivo = del_archivo;
            } else if n.contains("SECTION") && !n.contains("CUT") {
                if let Some(s) = fila.t(&[
                    "AnalSect",
                    "Section Property",
                    "SectionProperty",
                    "Section",
                    "SectionName",
                    "DesignSect",
                    "Property",
                ]) {
                    b.seccion = Some(s.into());
                }
                if let Some(mp) = fila
                    .t(&["MatProp", "Material"])
                    .filter(|x| !x.eq_ignore_ascii_case("default"))
                {
                    b.material = Some(mp.into());
                }
            } else if n.contains("LOCAL AXES") {
                if let Some(a) = fila.n(&["Angle", "Rotation"]) {
                    b.angulo = a;
                }
            } else if n.contains("INSERTION") {
                if let Some(c) = fila.t(&["CardinalPt", "Cardinal Point"]) {
                    b.punto_cardinal = c
                        .split(|c: char| !c.is_ascii_digit())
                        .next()
                        .and_then(|x| x.parse().ok())
                        .filter(|x| (1..=11).contains(x))
                        .unwrap_or(10);
                }
            }
        }
    }

    // --- Las asignaciones a las áreas.
    for t in buscar(&|n| {
        (n.starts_with("AREA")
            || n.starts_with("FLOOR")
            || n.starts_with("SLAB")
            || n.starts_with("WALL")
            || n.starts_with("SHELL"))
            && n.contains("ASSIGN")
            && (n.contains("SECTION") || n == "SLAB PROPERTY ASSIGNMENTS")
    }) {
        for f in &t.filas {
            let fila = Fila(f);
            let Some(&k) = fila
                .t(&["Area", "UniqueName", "Unique Name", "Label"])
                .and_then(|x| area_de.get(x))
            else {
                continue;
            };
            if let Some(s) = fila.t(&[
                "Section",
                "Section Property",
                "SectionProperty",
                "Property",
                "SlabProp",
            ]) {
                m.areas[k].seccion = Some(s.into());
            }
        }
    }
    // El espesor y el tipo de cada área, de su sección.
    for k in 0..m.areas.len() {
        let s = m.areas[k].seccion.clone();
        if let Some(sec) = s.as_deref().and_then(|s| m.seccion_de_area(s)).cloned() {
            m.areas[k].espesor = sec.espesor;
            if !m.areas[k].tipo_del_archivo {
                let t = sec.tipo.as_deref().unwrap_or("").to_ascii_lowercase();
                if t.contains("wall") {
                    m.areas[k].tipo = TipoArea::Muro;
                } else if t.contains("slab")
                    || t.contains("deck")
                    || t.contains("footing")
                    || t.contains("drop")
                    || t.contains("mat")
                {
                    m.areas[k].tipo = TipoArea::Losa;
                }
            }
        }
    }

    // --- Los apoyos.
    let mut apoyo_de: HashMap<usize, usize> = HashMap::new();
    for t in
        buscar(&|n| (n.starts_with("JOINT") || n.starts_with("POINT")) && n.contains("RESTRAINT"))
    {
        for f in &t.filas {
            let fila = Fila(f);
            let Some(&i) = fila.t(NOMBRE_DE_NUDO).and_then(|x| nudo_de.get(x)) else {
                continue;
            };
            let gdl = |a: &[&str]| fila.t(a).is_some_and(si);
            let r = [
                gdl(&["U1", "UX"]),
                gdl(&["U2", "UY"]),
                gdl(&["U3", "UZ"]),
                gdl(&["R1", "RX"]),
                gdl(&["R2", "RY"]),
                gdl(&["R3", "RZ"]),
            ];
            if r.iter().any(|x| *x) {
                apoyo_de.insert(i, m.apoyos.len());
                m.apoyos.push(Apoyo {
                    nudo: i,
                    impedidos: r,
                    muelle: false,
                });
            }
        }
    }
    for t in buscar(&|n| {
        (n.starts_with("JOINT") || n.starts_with("POINT"))
            && n.contains("SPRING")
            && n.contains("ASSIGN")
    }) {
        for f in &t.filas {
            let fila = Fila(f);
            let Some(&i) = fila.t(NOMBRE_DE_NUDO).and_then(|x| nudo_de.get(x)) else {
                continue;
            };
            match apoyo_de.get(&i) {
                Some(&k) => m.apoyos[k].muelle = true,
                None => {
                    apoyo_de.insert(i, m.apoyos.len());
                    m.apoyos.push(Apoyo {
                        nudo: i,
                        impedidos: [false; 6],
                        muelle: true,
                    });
                }
            }
        }
    }

    // --- La rejilla.
    for t in buscar(&|n| n == "GRID LINES" || n.contains("GRID DEFINITIONS - GRID LINES")) {
        let mut xs: Vec<(String, f64)> = Vec::new();
        let mut ys: Vec<(String, f64)> = Vec::new();
        for f in &t.filas {
            let fila = Fila(f);
            let dir = fila
                .t(&["AxisDir", "Grid Line Type", "Direction"])
                .unwrap_or("")
                .to_ascii_uppercase();
            let (Some(id), Some(c)) = (
                fila.t(&["GridID", "ID", "Label"]),
                fila.n(&["XRYZCoord", "Ordinate", "Coord"]),
            ) else {
                continue;
            };
            if dir.starts_with('X') {
                xs.push((id.into(), c));
            } else if dir.starts_with('Y') {
                ys.push((id.into(), c));
            }
        }
        rejilla(&mut m, &xs, &ys);
    }

    // --- Las cargas y las tablas que no son geometría.
    for t in &ts {
        let n = t.nombre.as_str();
        let clase = if n.contains("LOADS")
            && !n.contains("DEFINITION")
            && !n.starts_with("LOAD CASES")
        {
            "carga"
        } else if n.starts_with("LOAD PATTERN")
            || n.contains("LOAD CASE") && n.contains("DEFINITION")
            || n == "LOAD CASE DEFINITIONS"
            || n.starts_with("LOAD CASES")
            || n.starts_with("CASE - ")
        {
            "caso"
        } else if n.starts_with("COMBINATION") || n.contains("COMBO") || n.contains("COMBINATIONS")
        {
            "combinacion"
        } else if n.contains("DISPLACEMENT")
            || n.contains("REACTION")
            || n.contains("FORCES")
            || n.contains("STRESSES")
            || n.contains("MODAL")
            || n.contains("DRIFT")
            || n.contains("PERIOD")
            || n.contains("CENTER") && n.contains("MASS")
            || n.contains("ASSEMBLED")
            || n.contains("RESULTS")
        {
            "resultado"
        } else if (n.starts_with("MATERIAL PROPERTIES") && n.contains("GENERAL"))
            || (n.starts_with("FRAME SECTION PROPERT") && n.contains("GENERAL"))
            || n.starts_with("AREA SECTION PROPERT")
            || n.contains("SLAB PROPERTY")
            || n.contains("STORY DEFINITIONS")
            || n.starts_with("SLAB PROPERTIES")
            || n.starts_with("BEAM PROPERTIES")
            || n.starts_with("COLUMN PROPERTIES")
            || n == "WALL PROPERTIES"
            || n.starts_with("SOIL PROPERTIES")
            || n.starts_with("SPRING PROPERTIES")
            || n.contains("DIAPHRAGM")
            || n.starts_with("CONSTRAINT DEFINITIONS")
            || n.starts_with("JOINT CONSTRAINT")
            || n.contains("RESTRAINT ASSIGNMENTS")
            || n.contains("SPRING ASSIGNMENTS")
            || n == "SOIL PROPERTY ASSIGNMENTS"
            || n.starts_with("GROUPS")
            || n == "GROUP DEFINITIONS"
        {
            "definicion"
        } else {
            continue;
        };
        if t.filas.is_empty() {
            continue;
        }
        if clase == "carga" {
            for f in &t.filas {
                let fila = Fila(f);
                let patron = fila
                    .t(&[
                        "LoadPat",
                        "Load Pattern",
                        "LoadPattern",
                        "LoadCase",
                        "Load Case",
                        "Pattern",
                    ])
                    .unwrap_or("")
                    .to_string();
                let sobre =
                    if let Some(&i) = fila.t(&["Joint", "Point"]).and_then(|x| nudo_de.get(x)) {
                        Some(Sobre::Nudo(i))
                    } else if let Some(&i) = fila
                        .t(&["Frame", "Beam", "Column", "Brace"])
                        .and_then(|x| barra_de.get(&(0, x.to_string())))
                    {
                        Some(Sobre::Barra(i))
                    } else if let Some(&i) = fila
                        .t(&["Area", "Floor", "Wall", "Slab"])
                        .and_then(|x| area_de.get(x))
                    {
                        Some(Sobre::Area(i))
                    } else if let Some(u) = fila.t(&["UniqueName", "Unique Name", "Label"]) {
                        if n.starts_with("JOINT") || n.starts_with("POINT") {
                            nudo_de.get(u).map(|&i| Sobre::Nudo(i))
                        } else if n.starts_with("FRAME")
                            || n.starts_with("BEAM")
                            || n.starts_with("COLUMN")
                        {
                            barra_de.get(&(0, u.to_string())).map(|&i| Sobre::Barra(i))
                        } else {
                            area_de.get(u).map(|&i| Sobre::Area(i))
                        }
                    } else {
                        None
                    };
                if let Some(s) = sobre {
                    let que = n.rsplit(" - ").next().unwrap_or("").to_ascii_lowercase();
                    let texto = resto(
                        f,
                        &[
                            "Joint",
                            "Point",
                            "Frame",
                            "Area",
                            "UniqueName",
                            "Unique Name",
                            "Label",
                            "LoadPat",
                            "Load Pattern",
                            "LoadPattern",
                            "GUID",
                            "Story",
                        ],
                    )
                    .into_iter()
                    .filter(|(_, v)| numero(v) != Some(0.0))
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                    m.cargas.push(Carga {
                        patron,
                        sobre: s,
                        texto: format!("{que}: {texto}").trim().to_string(),
                    });
                }
            }
        }
        m.tablas.push(a_tabla(t, clase));
    }

    m
}

/// Lo que queda de un renglón quitando unas claves.
fn resto(f: &[(String, String)], quitar: &[&str]) -> Vec<(String, String)> {
    let q: Vec<String> = quitar.iter().map(|k| normal(k)).collect();
    f.iter()
        .filter(|(k, v)| !q.contains(&normal(k)) && !v.trim().is_empty())
        .cloned()
        .collect()
}

/// Una tabla cruda como [`Tabla`]: las columnas, todas las claves en el orden en que salen.
pub fn a_tabla(t: &TablaCruda, clase: &str) -> Tabla {
    let mut columnas: Vec<String> = Vec::new();
    for f in &t.filas {
        for (k, _) in f {
            if k != "GUID" && !columnas.contains(k) {
                columnas.push(k.clone());
            }
        }
    }
    let filas = t
        .filas
        .iter()
        .map(|f| {
            columnas
                .iter()
                .map(|c| {
                    f.iter()
                        .find(|(k, _)| k == c)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect();
    Tabla {
        nombre: t.nombre.clone(),
        clase: clase.into(),
        columnas,
        filas,
    }
}

/// Las medidas aproximadas de un perfil de catálogo, en las unidades del modelo.
pub fn aproximar(nombre: &str, u: &Unidades) -> Option<Forma> {
    let (f, unidad) = secciones::por_el_nombre(nombre)?;
    let a = crate::unidades::metros_de(unidad)? / u.a_metros;
    Some(escalar(&f, a))
}

/// Una forma con sus medidas por un factor.
pub fn escalar(f: &Forma, a: f64) -> Forma {
    match *f {
        Forma::Rectangular { h, b } => Forma::Rectangular { h: h * a, b: b * a },
        Forma::Circular { d } => Forma::Circular { d: d * a },
        Forma::Tubo { d, t } => Forma::Tubo { d: d * a, t: t * a },
        Forma::Cajon { h, b, tf, tw } => Forma::Cajon {
            h: h * a,
            b: b * a,
            tf: tf * a,
            tw: tw * a,
        },
        Forma::I {
            h,
            b,
            tf,
            tw,
            bb,
            tfb,
        } => Forma::I {
            h: h * a,
            b: b * a,
            tf: tf * a,
            tw: tw * a,
            bb: bb * a,
            tfb: tfb * a,
        },
        Forma::T { h, b, tf, tw } => Forma::T {
            h: h * a,
            b: b * a,
            tf: tf * a,
            tw: tw * a,
        },
        Forma::Canal { h, b, tf, tw } => Forma::Canal {
            h: h * a,
            b: b * a,
            tf: tf * a,
            tw: tw * a,
        },
        Forma::Angulo { h, b, tf, tw } => Forma::Angulo {
            h: h * a,
            b: b * a,
            tf: tf * a,
            tw: tw * a,
        },
        Forma::Desconocida => Forma::Desconocida,
    }
}

/// Los ejes de una rejilla en X y en Y, cada uno de lado a lado de los del otro sentido (con un margen).
pub fn rejilla(m: &mut ModeloEstructural, xs: &[(String, f64)], ys: &[(String, f64)]) {
    let rango = |v: &[(String, f64)]| -> Option<(f64, f64)> {
        let a = v.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
        let b = v.iter().map(|x| x.1).fold(f64::NEG_INFINITY, f64::max);
        a.is_finite().then_some((a, b))
    };
    let (rx, ry) = (rango(xs), rango(ys));
    let margen = |r: Option<(f64, f64)>| {
        r.map(|(a, b)| {
            let m = ((b - a) * 0.08).max(1.0 / 1.0e9);
            (a - m, b + m)
        })
    };
    let (x0, x1) = margen(rx).unwrap_or((-1.0, 1.0));
    let (y0, y1) = margen(ry).unwrap_or((-1.0, 1.0));
    for (n, x) in xs {
        m.ejes.push(Eje {
            nombre: n.clone(),
            a: [*x, y0],
            b: [*x, y1],
        });
    }
    for (n, y) in ys {
        m.ejes.push(Eje {
            nombre: n.clone(),
            a: [x0, *y],
            b: [x1, *y],
        });
    }
}
