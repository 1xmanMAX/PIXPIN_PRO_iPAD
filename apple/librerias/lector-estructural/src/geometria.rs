//! **El modelo de cálculo hecho formas 3D**, en metros y con Z arriba:
//!
//! - cada **barra**, su sección **extruida** (rectangular, circular, tubo, cajón, I, T, canal, ángulo) en sus ejes
//!   locales de CSI —el 1 de i a j; el 2 hacia arriba en el plano vertical que contiene al 1 (en una vertical, el
//!   X global); el 3 = 1 × 2—, girada su ángulo y movida a su punto de inserción; sin sección conocida, una barra
//!   fina cuadrada;
//! - cada **área**, una placa con su espesor (si no se sabe, uno fino), triangulada por orejas; las losas, con su
//!   cara de arriba en su cota (como las dibuja ETABS);
//! - cada **apoyo**, su símbolo bajo el nudo: una placa (empotrado), una pirámide (articulado), una pirámide sobre
//!   una placa (deslizante) o un muelle;
//! - los **sólidos**, sus seis caras.
//!
//! Los colores, por el tipo de elemento y su material (hormigón, acero).

use crate::modelo::*;
use crate::secciones::{area_con_signo, contornos};

/// Qué es cada pieza (para nombrarla, filtrarla y darle color).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clase {
    Viga,
    Columna,
    Arriostre,
    Barra,
    Enlace,
    Cable,
    Losa,
    Muro,
    Rampa,
    Area,
    Solido,
    Apoyo,
}

impl Clase {
    /// La clase IFC más cercana (la usa el visor para nombrar y filtrar, como en un IFC).
    pub fn ifc(self) -> &'static str {
        match self {
            Clase::Viga => "IfcBeam",
            Clase::Columna => "IfcColumn",
            Clase::Arriostre | Clase::Barra => "IfcMember",
            Clase::Enlace => "IfcStructuralLink",
            Clase::Cable => "IfcTendon",
            Clase::Losa => "IfcSlab",
            Clase::Muro => "IfcWall",
            Clase::Rampa => "IfcRamp",
            Clase::Area => "IfcPlate",
            Clase::Solido => "IfcBuildingElementProxy",
            Clase::Apoyo => "IfcBearing",
        }
    }

    /// Su nombre en español.
    pub fn nombre(self) -> &'static str {
        match self {
            Clase::Viga => "Viga",
            Clase::Columna => "Columna",
            Clase::Arriostre => "Arriostre",
            Clase::Barra => "Barra",
            Clase::Enlace => "Enlace",
            Clase::Cable => "Cable",
            Clase::Losa => "Losa",
            Clase::Muro => "Muro",
            Clase::Rampa => "Rampa",
            Clase::Area => "Área",
            Clase::Solido => "Sólido",
            Clase::Apoyo => "Apoyo",
        }
    }
}

/// De qué elemento del modelo sale una pieza.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum De {
    Barra(usize),
    Area(usize),
    Solido(usize),
    Apoyo(usize),
}

/// Una pieza: una malla cerrada en metros, con sus normales por vértice.
#[derive(Debug, Clone, PartialEq)]
pub struct Pieza {
    pub clase: Clase,
    pub de: De,
    pub nombre: String,
    pub piso: Option<usize>,
    pub puntos: Vec<[f64; 3]>,
    pub normales: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    /// RGBA, de 0 a 1.
    pub color: [f32; 4],
    /// Si se dibuja sin su sección de verdad (sin sección, o con medidas aproximadas).
    pub sin_seccion: bool,
}

/// **La escena**: las piezas y los niveles (nombre y cota en metros, de abajo arriba).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Escena {
    pub piezas: Vec<Pieza>,
    pub niveles: Vec<(String, f64)>,
}

/// La caja del modelo (min, max), en unidades del archivo.
pub fn caja(m: &ModeloEstructural) -> Option<([f64; 3], [f64; 3])> {
    let mut a = [f64::INFINITY; 3];
    let mut b = [f64::NEG_INFINITY; 3];
    let usados = m
        .barras
        .iter()
        .flat_map(|x| [x.i, x.j])
        .chain(m.areas.iter().flat_map(|x| x.nudos.iter().copied()))
        .chain(m.apoyos.iter().map(|x| x.nudo))
        .chain(m.solidos.iter().flat_map(|x| x.nudos.iter().copied()));
    let mut hay = false;
    for i in usados {
        if let Some(n) = m.nudos.get(i) {
            hay = true;
            for k in 0..3 {
                a[k] = a[k].min(n.p[k]);
                b[k] = b[k].max(n.p[k]);
            }
        }
    }
    hay.then_some((a, b))
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn esc(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn punto(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cruz(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn largo(a: [f64; 3]) -> f64 {
    punto(a, a).sqrt()
}
fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = largo(a);
    (l > 1e-12 && l.is_finite()).then(|| esc(a, 1.0 / l))
}
fn f32s(a: [f64; 3]) -> [f32; 3] {
    [a[0] as f32, a[1] as f32, a[2] as f32]
}

/// **Los ejes locales de una barra** (de CSI): el 1 de i a j, el 2 y el 3, ya girados `angulo` grados.
pub fn ejes_locales(p: [f64; 3], q: [f64; 3], angulo: f64) -> Option<[[f64; 3]; 3]> {
    let e1 = unit(sub(q, p))?;
    let (e2, e3) = if e1[2].abs() > 0.999 {
        // Vertical: el 2 es el X global.
        let e2 = [1.0, 0.0, 0.0];
        (e2, cruz(e1, e2))
    } else {
        let e2 = unit(sub([0.0, 0.0, 1.0], esc(e1, e1[2])))?;
        (e2, cruz(e1, e2))
    };
    let a = angulo.to_radians();
    let (c, s) = (a.cos(), a.sin());
    let r2 = add(esc(e2, c), esc(e3, s));
    let r3 = add(esc(e2, -s), esc(e3, c));
    Some([e1, r2, r3])
}

/// **La sección de una barra puesta en su sitio**: sus contornos (el de fuera y, si es hueca, el de dentro) como
/// desplazamientos en METROS desde el eje de la barra, ya girada y en su punto de inserción; `e1` es la dirección
/// de la barra. `real`: si la forma sale del archivo (si no, una barra fina de `fino` metros).
pub struct SeccionPuesta {
    pub e1: [f64; 3],
    pub contornos: Vec<Vec<[f64; 3]>>,
    pub real: bool,
}

/// La sección de la barra `b` en su sitio (ver [`SeccionPuesta`]); `None` si la barra no tiene largo.
pub fn seccion_puesta(
    m: &ModeloEstructural,
    b: &Barra,
    lados: usize,
    fino: f64,
) -> Option<SeccionPuesta> {
    let a = m.unidades.a_metros;
    let p = esc(m.nudos.get(b.i)?.p, a);
    let q = esc(m.nudos.get(b.j)?.p, a);
    let [e1, e2, e3] = ejes_locales(p, q, b.angulo)?;
    let sec = b.seccion.as_deref().and_then(|s| m.seccion(s));
    let mut forma = sec
        .map(|s| crate::csi_tablas::escalar(&s.forma, a))
        .unwrap_or(Forma::Desconocida);
    let real = forma.valida();
    if !real {
        forma = Forma::Rectangular { h: fino, b: fino };
    }
    let (h, w) = forma.caja();
    let (fila, col) = cardinal(b.punto_cardinal);
    let desplaza = add(esc(e2, -fila * h / 2.0), esc(e3, -col * w / 2.0));
    let contornos = contornos(&forma, lados)
        .into_iter()
        .map(|c| {
            c.into_iter()
                .map(|[u, v]| add(desplaza, add(esc(e2, u), esc(e3, v))))
                .collect()
        })
        .collect();
    Some(SeccionPuesta {
        e1,
        contornos,
        real,
    })
}

/// Dónde cae el eje de la barra en su sección según su punto de inserción de CSI: (fila, columna) en medios cantos
/// y medios anchos.
fn cardinal(k: u8) -> (f64, f64) {
    match k {
        1 => (-1.0, -1.0),
        2 => (-1.0, 0.0),
        3 => (-1.0, 1.0),
        4 => (0.0, -1.0),
        6 => (0.0, 1.0),
        7 => (1.0, -1.0),
        8 => (1.0, 0.0),
        9 => (1.0, 1.0),
        _ => (0.0, 0.0),
    }
}

/// Una malla que se va llenando.
#[derive(Default)]
struct Malla {
    p: Vec<[f64; 3]>,
    n: Vec<[f32; 3]>,
    i: Vec<u32>,
}

impl Malla {
    fn v(&mut self, p: [f64; 3], n: [f64; 3]) -> u32 {
        self.p.push(p);
        self.n.push(f32s(n));
        (self.p.len() - 1) as u32
    }
    /// Un polígono plano (convexo o no) con su normal: triangulado por orejas en su plano.
    fn poligono(&mut self, pts: &[[f64; 3]], n: [f64; 3]) {
        if pts.len() < 3 {
            return;
        }
        let Some(u) = unit(sub(pts[1], pts[0])).or_else(|| unit(sub(pts[2], pts[0]))) else {
            return;
        };
        let v = cruz(n, u);
        let plano: Vec<[f64; 2]> = pts
            .iter()
            .map(|p| {
                let d = sub(*p, pts[0]);
                [punto(d, u), punto(d, v)]
            })
            .collect();
        let tri = orejas(&plano);
        let base: Vec<u32> = pts.iter().map(|p| self.v(*p, n)).collect();
        for [a, b, c] in tri {
            self.i.extend([base[a], base[b], base[c]]);
        }
    }
    /// Un cuadrilátero (a, b, c, d en orden antihorario visto desde fuera) con su normal.
    fn quad(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3], n: [f64; 3]) {
        let k = [self.v(a, n), self.v(b, n), self.v(c, n), self.v(d, n)];
        self.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }
}

/// **Triangulación por orejas** de un polígono simple en 2D (cualquier sentido): índices de a tres.
pub fn orejas(p: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let n = p.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if area_con_signo(p) < 0.0 {
        idx.reverse();
    }
    let cruz2 = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let dentro = |x: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        cruz2(a, b, x) >= 0.0 && cruz2(b, c, x) >= 0.0 && cruz2(c, a, x) >= 0.0
    };
    let mut t = Vec::with_capacity(n - 2);
    let mut vueltas = 0;
    while idx.len() > 3 && vueltas < 4 * n * n {
        vueltas += 1;
        let m = idx.len();
        let mut corto = false;
        for k in 0..m {
            let (a, b, c) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            if cruz2(p[a], p[b], p[c]) <= 1e-18 {
                continue;
            }
            if idx
                .iter()
                .any(|&o| o != a && o != b && o != c && dentro(p[o], p[a], p[b], p[c]))
            {
                continue;
            }
            t.push([a, b, c]);
            idx.remove(k);
            corto = true;
            break;
        }
        if !corto {
            // Degenerado: un abanico con lo que queda.
            break;
        }
    }
    for k in 1..idx.len().saturating_sub(1) {
        t.push([idx[0], idx[k], idx[k + 1]]);
    }
    t
}

/// Cómo se ve: el color de cada clase según su material.
pub fn color(clase: Clase, material: ClaseDeMaterial) -> [f32; 4] {
    let hormigon =
        material == ClaseDeMaterial::Hormigon || material == ClaseDeMaterial::Albanileria;
    let madera = material == ClaseDeMaterial::Madera;
    let c: [f32; 3] = match clase {
        Clase::Viga if hormigon => [0.80, 0.70, 0.55],
        Clase::Viga if madera => [0.72, 0.52, 0.30],
        Clase::Viga => [0.93, 0.58, 0.18],
        Clase::Columna if hormigon => [0.60, 0.66, 0.76],
        Clase::Columna if madera => [0.62, 0.45, 0.28],
        Clase::Columna => [0.22, 0.50, 0.88],
        Clase::Arriostre | Clase::Barra if hormigon => [0.62, 0.74, 0.58],
        Clase::Arriostre => [0.28, 0.72, 0.35],
        Clase::Barra => [0.55, 0.62, 0.70],
        Clase::Enlace => [0.78, 0.32, 0.78],
        Clase::Cable => [0.30, 0.30, 0.34],
        Clase::Losa => [0.82, 0.82, 0.80],
        Clase::Muro if hormigon => [0.74, 0.68, 0.66],
        Clase::Muro => [0.70, 0.72, 0.78],
        Clase::Rampa => [0.78, 0.76, 0.70],
        Clase::Area => [0.70, 0.80, 0.88],
        Clase::Solido => [0.66, 0.64, 0.62],
        Clase::Apoyo => [0.12, 0.74, 0.36],
    };
    let alfa = if matches!(clase, Clase::Losa | Clase::Area) {
        0.82
    } else {
        1.0
    };
    [c[0], c[1], c[2], alfa]
}

/// Opciones de la escena.
#[derive(Debug, Clone, Copy)]
pub struct Opciones {
    /// Los lados de un círculo.
    pub lados_circulo: usize,
    /// A partir de cuántas barras las secciones se simplifican a su caja (para que un edificio grande quepa).
    pub barras_para_simplificar: usize,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones {
            lados_circulo: 12,
            barras_para_simplificar: 25_000,
        }
    }
}

/// **La escena de un modelo.**
pub fn escena(m: &ModeloEstructural, op: &Opciones) -> Escena {
    let a = m.unidades.a_metros;
    let Some((c0, c1)) = caja(m) else {
        return Escena::default();
    };
    let diag = largo(sub(c1, c0)) * a;
    let diag = if diag.is_finite() && diag > 0.0 {
        diag
    } else {
        1.0
    };
    let fino = (diag * 0.004).clamp(0.02, 0.4);
    let placa = (diag * 0.004).clamp(0.02, 0.25);
    let simplificar = m.barras.len() > op.barras_para_simplificar;
    let lados = if simplificar { 8 } else { op.lados_circulo };
    let mut e = Escena {
        piezas: Vec::with_capacity(m.barras.len() + m.areas.len() + m.apoyos.len()),
        niveles: m
            .pisos
            .iter()
            .map(|p| (p.nombre.clone(), p.cota * a))
            .collect(),
    };
    let mpos = |i: usize| esc(m.nudos[i].p, a);

    // --- Las barras.
    // Cada pieza por su lado, en varios hilos si son muchas (las barras no dependen unas de otras).
    let de = |k: usize, b: &Barra| -> Option<Pieza> {
        let (p, q) = (mpos(b.i), mpos(b.j));
        let [e1, e2, e3] = ejes_locales(p, q, b.angulo)?;
        let sec = b.seccion.as_deref().and_then(|s| m.seccion(s));
        let material = m
            .material_de_barra(b)
            .map(|n| {
                m.material(n)
                    .map(|x| x.clase())
                    .unwrap_or_else(|| clase_de_material(n))
            })
            .unwrap_or(ClaseDeMaterial::Otro);
        let mut forma = sec
            .map(|s| crate::csi_tablas::escalar(&s.forma, a))
            .unwrap_or(Forma::Desconocida);
        let sin_seccion = !forma.valida() || sec.is_some_and(|s| s.aproximada);
        if !forma.valida() {
            let g = if b.tipo == TipoBarra::Cable {
                fino * 0.4
            } else {
                fino
            };
            forma = Forma::Rectangular { h: g, b: g };
        }
        if simplificar && !matches!(forma, Forma::Rectangular { .. } | Forma::Circular { .. }) {
            let (h, w) = forma.caja();
            forma = Forma::Rectangular { h, b: w };
        }
        let (h, w) = forma.caja();
        // El punto de inserción: dónde cae el eje de la barra en su sección.
        let (fila, col) = cardinal(b.punto_cardinal);
        let desplaza = add(esc(e2, -fila * h / 2.0), esc(e3, -col * w / 2.0));
        let (p, q) = (add(p, desplaza), add(q, desplaza));
        let cs = contornos(&forma, lados);
        let mut malla = Malla::default();
        extruir(
            &mut malla,
            &cs,
            p,
            q,
            e1,
            e2,
            e3,
            matches!(forma, Forma::Circular { .. } | Forma::Tubo { .. }),
        );
        let clase = match b.tipo {
            TipoBarra::Viga => Clase::Viga,
            TipoBarra::Columna => Clase::Columna,
            TipoBarra::Arriostre => Clase::Arriostre,
            TipoBarra::Barra => Clase::Barra,
            TipoBarra::Enlace => Clase::Enlace,
            TipoBarra::Cable | TipoBarra::Tendon => Clase::Cable,
        };
        Some(Pieza {
            clase,
            de: De::Barra(k),
            nombre: b.nombre.clone(),
            piso: b.piso,
            puntos: malla.p,
            normales: malla.n,
            indices: malla.i,
            color: color(clase, material),
            sin_seccion,
        })
    };
    e.piezas.extend(en_paralelo(&m.barras, &de));

    // --- Las áreas.
    let de = |k: usize, ar: &Area| -> Option<Pieza> {
        let pts: Vec<[f64; 3]> = ar.nudos.iter().map(|&i| mpos(i)).collect();
        let n = newell(&pts)?;
        let clase = match ar.tipo {
            TipoArea::Losa => Clase::Losa,
            TipoArea::Muro => Clase::Muro,
            TipoArea::Rampa => Clase::Rampa,
            TipoArea::Area => {
                // Por su posición: vertical, un muro; horizontal, una losa.
                if n[2].abs() < 0.1 {
                    Clase::Muro
                } else if n[2].abs() > 0.95 {
                    Clase::Losa
                } else {
                    Clase::Area
                }
            }
        };
        let t = ar
            .espesor
            .map(|t| t * a)
            .filter(|t| t.is_finite() && *t > 0.0 && *t < diag);
        let espesor = t.unwrap_or(placa);
        // Las losas, con su cara de arriba en su cota.
        let n_arriba = if n[2] < 0.0 { esc(n, -1.0) } else { n };
        let centro = if clase == Clase::Losa && n_arriba[2] > 0.95 {
            esc(n_arriba, -espesor / 2.0)
        } else {
            [0.0; 3]
        };
        let arriba: Vec<[f64; 3]> = pts
            .iter()
            .map(|p| add(add(*p, centro), esc(n, espesor / 2.0)))
            .collect();
        let abajo: Vec<[f64; 3]> = pts
            .iter()
            .map(|p| add(add(*p, centro), esc(n, -espesor / 2.0)))
            .collect();
        let mut malla = Malla::default();
        malla.poligono(&arriba, n);
        let mut rev = abajo.clone();
        rev.reverse();
        malla.poligono(&rev, esc(n, -1.0));
        for q in 0..pts.len() {
            let r = (q + 1) % pts.len();
            let lado = sub(arriba[r], arriba[q]);
            let Some(fuera) = unit(cruz(lado, n)) else {
                continue;
            };
            malla.quad(abajo[q], abajo[r], arriba[r], arriba[q], fuera);
        }
        let material = m
            .material_de_area(ar)
            .map(|n| {
                m.material(n)
                    .map(|x| x.clase())
                    .unwrap_or_else(|| clase_de_material(n))
            })
            .unwrap_or(ClaseDeMaterial::Hormigon);
        Some(Pieza {
            clase,
            de: De::Area(k),
            nombre: ar.nombre.clone(),
            piso: ar.piso,
            puntos: malla.p,
            normales: malla.n,
            indices: malla.i,
            color: color(clase, material),
            sin_seccion: t.is_none(),
        })
    };
    e.piezas.extend(en_paralelo(&m.areas, &de));

    // --- Los sólidos.
    for (k, s) in m.solidos.iter().enumerate() {
        if s.nudos.len() != 8 {
            continue;
        }
        let p: Vec<[f64; 3]> = s.nudos.iter().map(|&i| mpos(i)).collect();
        // SAP2000 los numera en rejilla (1 2 / 3 4 abajo, 5 6 / 7 8 arriba); OpenSees, en vuelta (1 2 3 4).
        let caras: [[usize; 4]; 6] = if m.formato == Formato::OpenSees {
            [
                [0, 3, 2, 1],
                [4, 5, 6, 7],
                [0, 1, 5, 4],
                [1, 2, 6, 5],
                [2, 3, 7, 6],
                [3, 0, 4, 7],
            ]
        } else {
            [
                [0, 2, 3, 1],
                [4, 5, 7, 6],
                [0, 1, 5, 4],
                [1, 3, 7, 5],
                [3, 2, 6, 7],
                [2, 0, 4, 6],
            ]
        };
        let centro = esc(p.iter().fold([0.0; 3], |s, x| add(s, *x)), 1.0 / 8.0);
        let mut malla = Malla::default();
        for c in caras {
            let mut v: Vec<[f64; 3]> = c.iter().map(|&i| p[i]).collect();
            let Some(mut n) = newell(&v) else { continue };
            let medio = esc(v.iter().fold([0.0; 3], |s, x| add(s, *x)), 0.25);
            if punto(n, sub(medio, centro)) < 0.0 {
                n = esc(n, -1.0);
                v.reverse();
            }
            malla.poligono(&v, n);
        }
        e.piezas.push(Pieza {
            clase: Clase::Solido,
            de: De::Solido(k),
            nombre: s.nombre.clone(),
            piso: None,
            puntos: malla.p,
            normales: malla.n,
            indices: malla.i,
            color: color(Clase::Solido, ClaseDeMaterial::Otro),
            sin_seccion: false,
        });
    }

    // --- Los apoyos.
    let s = (diag * 0.012).clamp(0.08, 1.2);
    for (k, ap) in m.apoyos.iter().enumerate() {
        let Some(nudo) = m.nudos.get(ap.nudo) else {
            continue;
        };
        let o = esc(nudo.p, a);
        let mut malla = Malla::default();
        match ap.clase() {
            ClaseDeApoyo::Empotrado => caja_en(
                &mut malla,
                [o[0] - s / 2.0, o[1] - s / 2.0, o[2] - s * 0.3],
                [o[0] + s / 2.0, o[1] + s / 2.0, o[2]],
            ),
            ClaseDeApoyo::Articulado => piramide(&mut malla, o, s * 0.8, s),
            ClaseDeApoyo::Deslizante => {
                piramide(&mut malla, o, s * 0.65, s * 0.85);
                caja_en(
                    &mut malla,
                    [o[0] - s / 2.0, o[1] - s / 2.0, o[2] - s * 0.95],
                    [o[0] + s / 2.0, o[1] + s / 2.0, o[2] - s * 0.78],
                );
            }
            ClaseDeApoyo::Muelle => {
                let cs = contornos(&Forma::Circular { d: s * 0.35 }, 8);
                extruir(
                    &mut malla,
                    &cs,
                    [o[0], o[1], o[2] - s],
                    o,
                    [0.0, 0.0, 1.0],
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    true,
                );
            }
        }
        e.piezas.push(Pieza {
            clase: Clase::Apoyo,
            de: De::Apoyo(k),
            nombre: nudo.nombre.clone(),
            piso: nudo.piso,
            puntos: malla.p,
            normales: malla.n,
            indices: malla.i,
            color: color(Clase::Apoyo, ClaseDeMaterial::Otro),
            sin_seccion: false,
        });
    }
    e
}

/// **Hace las piezas de una lista en varios hilos** (si son bastantes y el aparato tiene más de un núcleo), en el
/// orden de la lista. Las piezas no dependen unas de otras: cada hilo hace un trozo seguido.
fn en_paralelo<T: Sync>(
    lista: &[T],
    de: &(dyn Fn(usize, &T) -> Option<Pieza> + Sync),
) -> Vec<Pieza> {
    let hilos = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8);
    if hilos <= 1 || lista.len() < 4000 {
        return lista
            .iter()
            .enumerate()
            .filter_map(|(k, x)| de(k, x))
            .collect();
    }
    let trozo = lista.len().div_ceil(hilos);
    std::thread::scope(|s| {
        let tareas: Vec<_> = lista
            .chunks(trozo)
            .enumerate()
            .map(|(t, c)| {
                s.spawn(move || {
                    c.iter()
                        .enumerate()
                        .filter_map(|(k, x)| de(t * trozo + k, x))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        // Un hilo que se cae no tira la escena: sus piezas se rehacen aquí, en este hilo.
        let mut v = Vec::with_capacity(lista.len());
        for (t, h) in tareas.into_iter().enumerate() {
            match h.join() {
                Ok(p) => v.extend(p),
                Err(_) => {
                    let desde = t * trozo;
                    v.extend(
                        lista[desde..(desde + trozo).min(lista.len())]
                            .iter()
                            .enumerate()
                            .filter_map(|(k, x)| de(desde + k, x)),
                    );
                }
            }
        }
        v
    })
}

/// La normal de un polígono (Newell), o `None` si es degenerado.
pub fn newell(p: &[[f64; 3]]) -> Option<[f64; 3]> {
    let mut n = [0.0; 3];
    for k in 0..p.len() {
        let (a, b) = (p[k], p[(k + 1) % p.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    unit(n)
}

/// Extruye unos contornos (en `[v2, v3]`) de `p` a `q`. Con dos contornos (un tubo, un cajón), el de dentro va
/// al revés y las tapas son el anillo entre los dos.
#[allow(clippy::too_many_arguments)]
fn extruir(
    malla: &mut Malla,
    cs: &[Vec<[f64; 2]>],
    p: [f64; 3],
    q: [f64; 3],
    e1: [f64; 3],
    e2: [f64; 3],
    e3: [f64; 3],
    liso: bool,
) {
    let en = |o: [f64; 3], c: [f64; 2]| add(o, add(esc(e2, c[0]), esc(e3, c[1])));
    for (kc, c) in cs.iter().enumerate() {
        let n = c.len();
        if n < 3 {
            continue;
        }
        let fuera = |a: [f64; 2], b: [f64; 2]| -> [f64; 3] {
            let (d2, d3) = (b[0] - a[0], b[1] - a[1]);
            unit(add(esc(e2, d3), esc(e3, -d2))).unwrap_or(e2)
        };
        for k in 0..n {
            let (a, b) = (c[k], c[(k + 1) % n]);
            if liso {
                // Las normales de cada vértice, del centro hacia fuera (o hacia dentro en el hueco).
                let r = |x: [f64; 2]| {
                    let s = if kc == 0 { 1.0 } else { -1.0 };
                    unit(add(esc(e2, x[0] * s), esc(e3, x[1] * s))).unwrap_or(e2)
                };
                let (na, nb) = (r(a), r(b));
                let v = [
                    malla.v(en(p, a), na),
                    malla.v(en(p, b), nb),
                    malla.v(en(q, b), nb),
                    malla.v(en(q, a), na),
                ];
                malla.i.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
            } else {
                malla.quad(en(p, a), en(p, b), en(q, b), en(q, a), fuera(a, b));
            }
        }
    }
    let menos = esc(e1, -1.0);
    if cs.len() >= 2 && cs[0].len() == cs[1].len() {
        // El anillo: el de fuera y el de dentro (dado la vuelta) a la par.
        let (f, mut d) = (cs[0].clone(), cs[1].clone());
        d.reverse();
        let n = f.len();
        for k in 0..n {
            let (a, b) = (f[k], f[(k + 1) % n]);
            let (c, dd) = (d[(k + 1) % n], d[k]);
            malla.quad(en(q, a), en(q, b), en(q, c), en(q, dd), e1);
            malla.quad(en(p, dd), en(p, c), en(p, b), en(p, a), menos);
        }
    } else if let Some(c) = cs.first() {
        let fin: Vec<[f64; 3]> = c.iter().map(|x| en(q, *x)).collect();
        malla.poligono(&fin, e1);
        let mut ini: Vec<[f64; 3]> = c.iter().map(|x| en(p, *x)).collect();
        ini.reverse();
        malla.poligono(&ini, menos);
    }
}

/// Una caja alineada con los ejes.
fn caja_en(malla: &mut Malla, a: [f64; 3], b: [f64; 3]) {
    let v = |x: usize, y: usize, z: usize| {
        [
            if x == 0 { a[0] } else { b[0] },
            if y == 0 { a[1] } else { b[1] },
            if z == 0 { a[2] } else { b[2] },
        ]
    };
    malla.quad(
        v(0, 0, 1),
        v(1, 0, 1),
        v(1, 1, 1),
        v(0, 1, 1),
        [0.0, 0.0, 1.0],
    );
    malla.quad(
        v(0, 1, 0),
        v(1, 1, 0),
        v(1, 0, 0),
        v(0, 0, 0),
        [0.0, 0.0, -1.0],
    );
    malla.quad(
        v(0, 0, 0),
        v(1, 0, 0),
        v(1, 0, 1),
        v(0, 0, 1),
        [0.0, -1.0, 0.0],
    );
    malla.quad(
        v(1, 1, 0),
        v(0, 1, 0),
        v(0, 1, 1),
        v(1, 1, 1),
        [0.0, 1.0, 0.0],
    );
    malla.quad(
        v(0, 1, 0),
        v(0, 0, 0),
        v(0, 0, 1),
        v(0, 1, 1),
        [-1.0, 0.0, 0.0],
    );
    malla.quad(
        v(1, 0, 0),
        v(1, 1, 0),
        v(1, 1, 1),
        v(1, 0, 1),
        [1.0, 0.0, 0.0],
    );
}

/// Una pirámide de base cuadrada `lado` con la punta en `o` y la base `alto` más abajo.
fn piramide(malla: &mut Malla, o: [f64; 3], alto: f64, lado: f64) {
    let h = lado / 2.0;
    let z = o[2] - alto;
    let b = [
        [o[0] - h, o[1] - h, z],
        [o[0] + h, o[1] - h, z],
        [o[0] + h, o[1] + h, z],
        [o[0] - h, o[1] + h, z],
    ];
    malla.poligono(&[b[3], b[2], b[1], b[0]], [0.0, 0.0, -1.0]);
    for k in 0..4 {
        let (p, q) = (b[k], b[(k + 1) % 4]);
        let Some(n) = unit(cruz(sub(q, p), sub(o, p))) else {
            continue;
        };
        let v = [malla.v(p, n), malla.v(q, n), malla.v(o, n)];
        malla.i.extend(v);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ejes_de_una_viga_y_una_columna() {
        let [e1, e2, e3] = ejes_locales([0.0; 3], [5.0, 0.0, 0.0], 0.0).unwrap();
        assert_eq!(e1, [1.0, 0.0, 0.0]);
        assert!((e2[2] - 1.0).abs() < 1e-12);
        assert!((e3[1] + 1.0).abs() < 1e-12);
        let [_, e2, _] = ejes_locales([0.0; 3], [0.0, 0.0, 3.0], 0.0).unwrap();
        assert_eq!(e2, [1.0, 0.0, 0.0]);
        let [_, e2, _] = ejes_locales([0.0; 3], [0.0, 0.0, 3.0], 90.0).unwrap();
        assert!((e2[1] - 1.0).abs() < 1e-12);
        assert!(ejes_locales([1.0; 3], [1.0; 3], 0.0).is_none());
    }

    #[test]
    fn orejas_de_una_ele() {
        let l = [
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
            [1.0, 1.0],
            [1.0, 2.0],
            [0.0, 2.0],
        ];
        let t = orejas(&l);
        assert_eq!(t.len(), 4);
        let area: f64 = t
            .iter()
            .map(|[a, b, c]| area_con_signo(&[l[*a], l[*b], l[*c]]).abs())
            .sum();
        assert!((area - 3.0).abs() < 1e-9);
    }

    /// El volumen de una malla cerrada (para comprobar que las caras van hacia fuera).
    fn volumen(p: &Pieza) -> f64 {
        p.indices
            .chunks_exact(3)
            .map(|t| {
                let (a, b, c) = (
                    p.puntos[t[0] as usize],
                    p.puntos[t[1] as usize],
                    p.puntos[t[2] as usize],
                );
                punto(a, cruz(b, c)) / 6.0
            })
            .sum()
    }

    #[test]
    fn una_viga_rectangular_tiene_su_volumen() {
        let mut m = ModeloEstructural::nuevo(Formato::Sap2000);
        m.unidades = crate::unidades::Unidades::de("kN", "m");
        m.nudos.push(Nudo {
            nombre: "1".into(),
            p: [0.0, 0.0, 3.0],
            piso: None,
        });
        m.nudos.push(Nudo {
            nombre: "2".into(),
            p: [6.0, 0.0, 3.0],
            piso: None,
        });
        m.secciones.push(Seccion {
            nombre: "V".into(),
            material: None,
            forma: Forma::Rectangular { h: 0.5, b: 0.3 },
            forma_texto: "Rect".into(),
            aproximada: false,
            propiedades: vec![],
        });
        m.barras.push(Barra {
            nombre: "B1".into(),
            i: 0,
            j: 1,
            tipo: TipoBarra::Viga,
            tipo_del_archivo: true,
            seccion: Some("V".into()),
            material: None,
            piso: None,
            angulo: 0.0,
            punto_cardinal: 8,
        });
        let e = escena(&m, &Opciones::default());
        let v = volumen(&e.piezas[0]);
        assert!((v - 6.0 * 0.5 * 0.3).abs() < 1e-9, "{v}");
        // Con el punto 8 (arriba al centro), la cara de arriba queda en la cota de la barra.
        let zmax = e.piezas[0]
            .puntos
            .iter()
            .map(|p| p[2])
            .fold(f64::MIN, f64::max);
        assert!((zmax - 3.0).abs() < 1e-9);
        for f in [
            Forma::I {
                h: 0.5,
                b: 0.2,
                tf: 0.02,
                tw: 0.01,
                bb: 0.2,
                tfb: 0.02,
            },
            Forma::Tubo { d: 0.4, t: 0.02 },
            Forma::Cajon {
                h: 0.4,
                b: 0.3,
                tf: 0.02,
                tw: 0.02,
            },
            Forma::Angulo {
                h: 0.1,
                b: 0.1,
                tf: 0.01,
                tw: 0.01,
            },
        ] {
            m.secciones[0].forma = f.clone();
            let e = escena(&m, &Opciones::default());
            assert!(volumen(&e.piezas[0]) > 0.0, "{f:?}");
        }
    }
}
