//! **Lo que el binario de ETABS dice de cada cosa además de dónde está** (29-nov-2026, el usuario mandó un `.edb` de
//! ETABS 21 sin su copia de texto: «mejóralo para que se pueda mejorar la visualización de este formato»): la
//! sección de cada barra con su forma y sus medidas, el material de cada sección (y su tipo: acero, hormigón…), el
//! espesor de las losas y muros, el giro, el punto de inserción y el tipo de cada barra, el piso de cada cosa, los
//! apoyos, las cargas sobre nudos y áreas y los ejes de la rejilla con sus nombres.
//!
//! Todo sale de **mirar el archivo como datos** (sala limpia, como el resto de [`crate::csi_binario`]): se buscaron
//! en él valores que se sabían (las medidas de un perfil de catálogo, la longitud de una barra, las cotas de los
//! ejes) y se vio dónde caen. Como un solo archivo no basta para estar seguro, **cada dato se comprueba** antes de
//! usarlo:
//!
//! - la sección de una barra va justo detrás de su longitud, que tiene que ser la de su tramo `CurveData`;
//! - la forma de una sección son un código (el `eFramePropType` de la API pública de CSI: 1 I, 2 canal, 3 T,
//!   4 ángulo, 5 doble ángulo, 6 cajón, 7 tubo, 8 rectangular, 9 circular…) y sus medidas, que tienen que ser
//!   positivas;
//! - el tipo de un material, el `eMatType` público (1 acero, 2 hormigón…), detrás de su nombre, su GUID y su color;
//! - la propiedad de un área va tras su superficie y su perímetro, que tienen que ser los de su polígono;
//! - los apoyos (`JointRestraint`) y las cargas (`JointForceLoad`, `ShellUniformLoad`) van **dentro** del registro
//!   de su nudo o de su área: son del último que se vio (el índice que llevan delante no es el de la lista, por eso
//!   antes no se sabía a qué nudo iba cada apoyo);
//! - un eje (`Guide`) con sus dos extremos en planta y su nombre («A», «1»…).
//!
//! Lo que no cuadra no se usa: la barra se queda sin sección (fina), el área sin espesor, y así.

use crate::csi_binario::{buscar, cadena, es_guid, f64_en, imprimible, nombre, texto, u32_en};

/// Una sección de barra tal como viene: su nombre, su material (por su número en la lista de materiales, desde 1),
/// el código de su forma y sus medidas (canto, ancho, ala, alma, …, ancho del ala de abajo, ala de abajo).
#[derive(Debug, Clone, PartialEq)]
pub struct SeccionCruda {
    pub nombre: String,
    pub material: Option<u32>,
    pub codigo: Option<u32>,
    pub medidas: [f64; 8],
    /// La base de perfiles de la que sale («European Section Database»), sin la ruta del archivo.
    pub biblioteca: Option<String>,
}

/// Una propiedad de área: su nombre, su material (número desde 1), su tipo (1 losa, 2 chapa, 3 muro) y su espesor.
#[derive(Debug, Clone, PartialEq)]
pub struct PropiedadDeArea {
    pub nombre: String,
    pub material: Option<u32>,
    pub tipo: Option<u32>,
    pub espesor: Option<f64>,
}

/// Lo que se lee de una barra además de sus nudos.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DatosDeBarra {
    /// El número de su etiqueta (C14, B230: el 14, el 230).
    pub etiqueta: Option<u32>,
    /// Su piso, por su número en la lista de pisos del archivo (desde 1; el primero es el de arriba).
    pub piso: Option<u32>,
    /// Su sección, por su número en la lista de secciones (desde 1).
    pub seccion: Option<u32>,
    pub angulo: Option<f64>,
    pub cardinal: Option<u8>,
    /// 1 columna, 2 viga, 3 arriostre (el `eFrameDesignOrientation` de la API pública).
    pub orientacion: Option<u32>,
}

/// La marca de una matriz de 3 × 3 (`01 · 3 · 3`): la de los ejes de la barra.
const MATRIZ: &[u8] = b"\x01\x03\x00\x00\x00\x03\x00\x00\x00";

fn real_positivo(x: f64) -> bool {
    x.is_finite() && x > 0.0 && x < 1e7
}

/// **Un material** (`MaterialProperty`): su nombre y su tipo (`eMatType`), si se lee.
pub fn material(c: &[u8]) -> Option<(String, Option<u32>)> {
    let (n, q) = nombre(c)?;
    let tipo = cadena(c, q).filter(|(g, _)| es_guid(g)).and_then(|(_, r)| {
        // Un byte, el color (4) y el tipo; detrás, el texto de su calidad («Grade 50», «f'c 4000 psi»).
        let t = u32_en(c, r + 5)?;
        let calidad = cadena(c, r + 9)?;
        ((1..=8).contains(&t) && (calidad.0.is_empty() || imprimible(calidad.0))).then_some(t)
    });
    Some((n, tipo))
}

/// El nombre del tipo de material (`eMatType`), en inglés como lo escribe CSI.
pub fn tipo_de_material(t: u32) -> Option<&'static str> {
    Some(match t {
        1 => "Steel",
        2 => "Concrete",
        3 => "NoDesign",
        4 => "Aluminum",
        5 => "ColdFormed",
        6 => "Rebar",
        7 => "Tendon",
        8 => "Masonry",
        _ => return None,
    })
}

/// **Una sección de barra** (`FrameSection`): nombre, material, forma y medidas.
pub fn seccion(c: &[u8]) -> Option<SeccionCruda> {
    let (n, q) = nombre(c)?;
    // Solo lo suyo: hasta la siguiente sección.
    let fin = buscar(&c[q..], b"\x01\x0cFrameSection")
        .map(|k| q + k)
        .unwrap_or(c.len());
    let c = &c[..fin];
    let cp = buscar(c, b"\x01\x12ConcreteProperties");
    let material = cp
        .and_then(|p| p.checked_sub(4))
        .and_then(|p| u32_en(c, p))
        .filter(|m| (1..=100_000).contains(m));
    // La forma va tras las capas de armadura (que pueden faltar).
    let mut desde = cp.unwrap_or(q);
    let mut k = desde;
    while let Some(d) = buscar(&c[k..], b"S_RebarLayer") {
        desde = k + d;
        k = k + d + 1;
    }
    let mut s = SeccionCruda {
        nombre: n,
        material,
        codigo: None,
        medidas: [0.0; 8],
        biblioteca: None,
    };
    let mut p = desde + 4;
    while p + 24 < c.len() {
        if c[p - 4..p] == [1, 0, 0, 0]
            && let Some(codigo) = u32_en(c, p).filter(|x| (1..=40).contains(x))
            && let Some(marca) = u32_en(c, p + 4).filter(|x| *x == 0 || *x == u32::MAX)
            && let Some((ruta, r1)) = cadena(c, p + 8)
            && (ruta.is_empty() || imprimible(ruta))
            && let Some((biblio, r2)) = cadena(c, r1)
            && (biblio.is_empty() || imprimible(biblio))
        {
            let _ = marca;
            let mut v = [0.0f64; 8];
            let mut ok = true;
            for (i, x) in v.iter_mut().enumerate() {
                match f64_en(c, r2 + 8 * i) {
                    Some(y) if y.is_finite() && (0.0..1e7).contains(&y) => *x = y,
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && real_positivo(v[0]) && real_positivo(v[1]) && v[0] > 1e-3 && v[1] > 1e-3 {
                s.codigo = Some(codigo);
                s.medidas = v;
                s.biblioteca = (!biblio.is_empty()).then(|| texto(biblio));
                break;
            }
        }
        p += 1;
    }
    Some(s)
}

/// La forma de una sección leída, con su nombre como lo escribe CSI (y si el material es hormigón, «Concrete …»).
pub fn forma(s: &SeccionCruda, hormigon: bool) -> (crate::Forma, String) {
    use crate::Forma;
    let [h, b, tf, tw, _, _, bb, tfb] = s.medidas;
    let ok = |x: f64| x.is_finite() && x > 0.0;
    let (f, t) = match s.codigo {
        Some(1) => (
            Forma::I {
                h,
                b,
                tf,
                tw,
                bb: if ok(bb) { bb } else { b },
                tfb: if ok(tfb) { tfb } else { tf },
            },
            "I/Wide Flange",
        ),
        Some(2) => (Forma::Canal { h, b, tf, tw }, "Channel"),
        Some(3) => (Forma::T { h, b, tf, tw }, "Tee"),
        Some(4) => (Forma::Angulo { h, b, tf, tw }, "Angle"),
        Some(5) => (Forma::T { h, b, tf, tw }, "Double Angle"),
        Some(6) => (Forma::Cajon { h, b, tf, tw }, "Box/Tube"),
        Some(7) => (
            Forma::Tubo {
                d: h,
                t: if ok(tf) { tf } else { tw },
            },
            "Pipe",
        ),
        Some(8) => (Forma::Rectangular { h, b }, "Rectangular"),
        Some(9) => (Forma::Circular { d: h }, "Circle"),
        Some(11) => (
            Forma::I {
                h,
                b,
                tf,
                tw,
                bb: b,
                tfb: tf,
            },
            "Double Channel",
        ),
        Some(12) => (
            Forma::I {
                h,
                b,
                tf,
                tw,
                bb: if ok(bb) { bb } else { b },
                tfb: if ok(tfb) { tfb } else { tf },
            },
            "Auto Select List",
        ),
        Some(13) => (Forma::Rectangular { h, b }, "Section Designer"),
        Some(_) => (Forma::Rectangular { h, b }, "General"),
        None => (Forma::Desconocida, ""),
    };
    // Las medidas de un I, un cajón o un tubo tienen que tener sentido: si no, su caja.
    let f = match f {
        Forma::I { tf, tw, .. } | Forma::Cajon { tf, tw, .. } | Forma::T { tf, tw, .. }
            if !(ok(tf) && ok(tw) && tf < h && tw < b) =>
        {
            Forma::Rectangular { h, b }
        }
        Forma::Tubo { d, t } if !(ok(t) && t < d / 2.0) => Forma::Circular { d },
        x => x,
    };
    let t = if hormigon && matches!(s.codigo, Some(8) | Some(9)) {
        format!("Concrete {t}")
    } else {
        t.to_string()
    };
    (f, t)
}

/// **Una propiedad de área** (`ShellProperty`): nombre, material, tipo y espesor.
pub fn propiedad_de_area(c: &[u8]) -> Option<PropiedadDeArea> {
    let (n, q) = nombre(c)?;
    let mut p = PropiedadDeArea {
        nombre: n,
        material: None,
        tipo: None,
        espesor: None,
    };
    let Some((g, r)) = cadena(c, q) else {
        return Some(p);
    };
    if !es_guid(g) {
        return Some(p);
    }
    // Un texto (vacío), el material, el tipo, un byte, dos enteros y los dos espesores (de membrana y de flexión).
    if let Some((_, r)) = cadena(c, r)
        && let (Some(mat), Some(tipo)) = (u32_en(c, r), u32_en(c, r + 4))
        && (1..=100_000).contains(&mat)
        && (1..=10).contains(&tipo)
        && c.get(r + 8).is_some_and(|b| *b <= 1)
    {
        p.material = Some(mat);
        p.tipo = Some(tipo);
        if let (Some(t1), Some(t2)) = (f64_en(c, r + 17), f64_en(c, r + 25))
            && real_positivo(t1)
            && t2.is_finite()
        {
            p.espesor = Some(if real_positivo(t2) { t1.max(t2) } else { t1 });
        }
    }
    Some(p)
}

/// **Lo de una barra** (`Frame`) tras su nombre: `r` empieza justo detrás del nombre y `largo` es el de su tramo.
pub fn datos_de_barra(r: &[u8], largo: Option<f64>) -> DatosDeBarra {
    let mut d = DatosDeBarra {
        etiqueta: u32_en(r, 0).filter(|x| (1..=10_000_000).contains(x)),
        piso: u32_en(r, 4).filter(|x| (1..=10_000).contains(x)),
        ..Default::default()
    };
    let Some(l) = largo.filter(|l| *l > 0.0) else {
        return d;
    };
    let Some(cd) = buscar(r, b"CurveData") else {
        return d;
    };
    // La matriz de sus ejes, su longitud y su sección; delante, su giro (12 bytes antes); más atrás, su orientación; más adelante, su
    // punto de inserción. Se toma la matriz que lleva detrás la longitud de la barra.
    let mut k = cd;
    for _ in 0..8 {
        let Some(m) = buscar(&r[k..], MATRIZ).map(|x| k + x) else {
            break;
        };
        k = m + 1;
        let Some(lm) = f64_en(r, m + 81) else { break };
        if (lm - l).abs() > 1e-6 * (1.0 + l) {
            continue;
        }
        d.seccion = u32_en(r, m + 89).filter(|x| (1..=1_000_000).contains(x));
        d.angulo = m
            .checked_sub(12)
            .and_then(|p| f64_en(r, p))
            .filter(|a| a.is_finite() && a.abs() <= 360.0);
        d.orientacion = m
            .checked_sub(55)
            .and_then(|p| u32_en(r, p))
            .filter(|x| (1..=3).contains(x));
        d.cardinal = u32_en(r, m + 167)
            .filter(|x| (1..=11).contains(x))
            .map(|x| x as u8);
        break;
    }
    d
}

/// **La propiedad de un área** (`Shell`): tras su polígono, su superficie, su perímetro, su centro y la propiedad
/// (dos veces). `pts` es su polígono, para comprobar la superficie.
pub fn propiedad_de_area_en(r: &[u8], pts: &[[f64; 3]]) -> Option<u32> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let sup = crate::ficha::superficie(pts);
    if sup.is_nan() || sup <= 0.0 {
        return None;
    }
    let marca: Vec<u8> = {
        let mut v = vec![1u8];
        v.extend((n as u32).to_le_bytes());
        v
    };
    let mut k = 0;
    while let Some(x) = buscar(&r[k..], &marca) {
        let p = k + x;
        k = p + 1;
        let q = p + 5 + 8 * n;
        let (Some(a), Some(per)) = (f64_en(r, q), f64_en(r, q + 8)) else {
            break;
        };
        if (a - sup).abs() > 1e-3 * sup || !real_positivo(per) {
            continue;
        }
        let (Some(i), Some(cero), Some(j)) =
            (u32_en(r, q + 40), u32_en(r, q + 44), u32_en(r, q + 48))
        else {
            break;
        };
        if i == j && cero == 0 && (1..=100_000).contains(&i) {
            return Some(i);
        }
    }
    None
}

/// **Un apoyo** (`JointRestraint`): los seis grados de libertad impedidos (UX, UY, UZ, RX, RY, RZ).
pub fn restriccion(c: &[u8]) -> Option<[bool; 6]> {
    // Un entero, un byte, `01 · 6` y seis bytes 0/1.
    if c.get(4) == Some(&0) && c.get(5) == Some(&1) && u32_en(c, 6) == Some(6) {
        let g = c.get(10..16)?;
        if g.iter().all(|x| *x <= 1) {
            let mut r = [false; 6];
            for k in 0..6 {
                r[k] = g[k] == 1;
            }
            return Some(r);
        }
    }
    None
}

/// **Una carga sobre un nudo** (`JointForceLoad`): el patrón (número desde 1) y las seis componentes.
pub fn carga_de_nudo(c: &[u8]) -> Option<(u32, [f64; 6])> {
    let patron = u32_en(c, 5).filter(|x| (1..=100_000).contains(x))?;
    if c.get(13) != Some(&1) || u32_en(c, 14) != Some(6) {
        return None;
    }
    let mut v = [0.0; 6];
    for (i, x) in v.iter_mut().enumerate() {
        *x = f64_en(c, 18 + 8 * i).filter(|y| y.is_finite() && y.abs() < 1e15)?;
    }
    Some((patron, v))
}

/// **Una carga repartida sobre un área** (`ShellUniformLoad`): el patrón, la dirección y el valor.
pub fn carga_de_area(c: &[u8]) -> Option<(u32, u32, f64)> {
    let patron = u32_en(c, 9).filter(|x| (1..=100_000).contains(x))?;
    let dir = u32_en(c, 17).filter(|x| (1..=11).contains(x))?;
    let v = f64_en(c, 21).filter(|y| y.is_finite() && y.abs() < 1e15)?;
    Some((patron, dir, v))
}

/// Cómo se dice la dirección de una carga de CSI (1–3 locales, 4–6 globales, 7–9 proyectadas, 10 gravedad).
pub fn direccion(d: u32) -> &'static str {
    match d {
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "X",
        5 => "Y",
        6 => "Z",
        7 => "X proy.",
        8 => "Y proy.",
        9 => "Z proy.",
        10 => "gravedad",
        _ => "gravedad proy.",
    }
}

/// **Un eje de la rejilla** (`Guide`): su nombre y sus dos extremos en planta, si los trae (las guías de los pisos y
/// la primera copia de los ejes no los traen).
pub fn eje(c: &[u8]) -> Option<(String, [f64; 4])> {
    let (n, q) = cadena(c, 0)?;
    if n.is_empty() || !imprimible(n) || n.len() > 40 {
        return None;
    }
    let (g, r) = cadena(c, q)?;
    if !es_guid(g) {
        return None;
    }
    let mut v = [0.0; 8];
    for (i, x) in v.iter_mut().enumerate() {
        *x = f64_en(c, r + 8 * i).filter(|y| y.is_finite() && y.abs() < 1e9)?;
    }
    let e = [v[2], v[3], v[4], v[5]];
    let l = ((e[2] - e[0]).powi(2) + (e[3] - e[1]).powi(2)).sqrt();
    (l > 1e-9).then(|| (texto(n), e))
}

// ---------------------------------------------------------------------------------------------------------------
// Para las pruebas: los mismos registros, inventados.

/// Escribe registros de ETABS inventados con la misma forma, para las pruebas (nunca archivos de nadie).
pub mod sintetico {
    use crate::csi_binario::sintetico::{cadena, guid, registro};

    fn reales(v: &mut Vec<u8>, x: &[f64]) {
        for a in x {
            v.extend(a.to_le_bytes());
        }
    }

    /// Un material: nombre, GUID, color, tipo (`eMatType`) y su calidad.
    pub fn material(v: &mut Vec<u8>, nombre: &str, tipo: u32, k: usize) {
        registro(v, "MaterialProperty", 3);
        v.push(1);
        cadena(v, nombre);
        cadena(v, &guid(700 + k));
        v.push(0);
        v.extend([0xff, 0, 0, 0]);
        v.extend(tipo.to_le_bytes());
        cadena(v, "Grade X");
        v.extend([0u8; 20]);
    }

    /// Una sección: su nombre, su material (desde 1), su código de forma y sus medidas.
    pub fn seccion(
        v: &mut Vec<u8>,
        nombre: &str,
        material: u32,
        codigo: u32,
        medidas: [f64; 8],
        k: usize,
    ) {
        registro(v, "FrameSection", 15);
        cadena(v, nombre);
        cadena(v, &guid(800 + k));
        cadena(v, "");
        v.extend(material.to_le_bytes());
        registro(v, "ConcreteProperties", 6);
        v.extend([1, 3, 0, 0, 0, 3, 0, 0, 0]);
        v.extend([0u8; 40]);
        registro(v, "S_RebarLayerNew", 2);
        for x in [1u32, 1, 2, 3, 9, 3] {
            v.extend(x.to_le_bytes());
        }
        reales(v, &[24.0, 0.0, 72.0]);
        v.extend(1u32.to_le_bytes());
        v.extend(codigo.to_le_bytes());
        v.extend(u32::MAX.to_le_bytes());
        cadena(v, "C:\\Biblioteca\\Perfiles.xml");
        cadena(v, "Perfiles de prueba");
        reales(v, &medidas);
        v.extend([0u8; 64]);
    }

    /// Una propiedad de área: nombre, material, tipo (1 losa, 3 muro) y espesor.
    pub fn propiedad_de_area(
        v: &mut Vec<u8>,
        nombre: &str,
        material: u32,
        tipo: u32,
        espesor: f64,
        k: usize,
    ) {
        registro(v, "ShellProperty", 8);
        cadena(v, nombre);
        cadena(v, &guid(900 + k));
        cadena(v, "");
        v.extend(material.to_le_bytes());
        v.extend(tipo.to_le_bytes());
        v.push(0);
        v.extend(1u32.to_le_bytes());
        v.extend(0u32.to_le_bytes());
        reales(v, &[espesor, espesor]);
        v.extend([0u8; 30]);
    }

    /// Lo que sigue al tramo de una barra: la orientación, el giro, la matriz de sus ejes, su longitud, su sección y
    /// su punto de inserción, en el mismo sitio que en el archivo.
    pub fn cola_de_barra(
        v: &mut Vec<u8>,
        orientacion: u32,
        angulo: f64,
        largo: f64,
        seccion: u32,
        cardinal: u32,
    ) {
        v.extend([0u8; 13]);
        // m − 59: otro entero; m − 55: la orientación; m − 12: el giro (y 4 bytes).
        v.extend(5u32.to_le_bytes());
        v.extend(orientacion.to_le_bytes());
        v.extend([0u8; 39]);
        reales(v, &[angulo]);
        v.extend([0u8; 4]);
        v.extend(super::MATRIZ);
        reales(v, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        reales(v, &[largo]);
        v.extend(seccion.to_le_bytes());
        // Hasta m + 167: el punto de inserción.
        let ya = 9 + 72 + 8 + 4;
        v.extend(vec![0u8; 167 - ya]);
        v.extend(cardinal.to_le_bytes());
        v.extend([0u8; 16]);
    }

    /// Un apoyo dentro del registro de su nudo.
    pub fn apoyo(v: &mut Vec<u8>, r: [bool; 6]) {
        registro(v, "JointRestraint", 1);
        v.extend(1u32.to_le_bytes());
        v.push(0);
        v.push(1);
        v.extend(6u32.to_le_bytes());
        v.extend(r.map(|x| x as u8));
        v.extend([0x1f, 0, 0, 0]);
        v.extend([0u8; 20]);
    }

    /// Una carga sobre el nudo de antes.
    pub fn carga_de_nudo(v: &mut Vec<u8>, patron: u32, f: [f64; 6]) {
        registro(v, "JointForceLoad", 1);
        v.extend(1u32.to_le_bytes());
        v.push(0);
        v.extend(patron.to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.push(1);
        v.extend(6u32.to_le_bytes());
        reales(v, &f);
        v.extend([0u8; 30]);
    }

    /// Una carga repartida sobre el área de antes.
    pub fn carga_de_area(v: &mut Vec<u8>, patron: u32, dir: u32, valor: f64) {
        registro(v, "ShellUniformLoad", 1);
        v.push(1);
        v.extend(1u32.to_le_bytes());
        v.extend(1u32.to_le_bytes());
        v.extend(patron.to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.extend(dir.to_le_bytes());
        reales(v, &[valor]);
        v.extend([0u8; 20]);
    }

    /// La cola de un área: su superficie, su perímetro, su centro y su propiedad.
    pub fn cola_de_area(v: &mut Vec<u8>, pts: &[[f64; 3]], propiedad: u32) {
        v.extend([0u8; 9]);
        v.push(1);
        v.extend((pts.len() as u32).to_le_bytes());
        for _ in pts {
            reales(v, &[1.0]);
        }
        let sup = crate::ficha::superficie(pts);
        let per: f64 = (0..pts.len())
            .map(|k| crate::modelo::distancia(pts[k], pts[(k + 1) % pts.len()]))
            .sum();
        reales(v, &[sup, per, 0.0, 0.0, 0.0]);
        v.extend(propiedad.to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.extend(propiedad.to_le_bytes());
        v.extend([0u8; 16]);
    }

    /// Un eje con su nombre y sus extremos.
    pub fn eje(v: &mut Vec<u8>, nombre: &str, a: [f64; 2], b: [f64; 2], k: usize) {
        registro(v, "Guide", 2);
        cadena(v, nombre);
        cadena(v, &guid(950 + k));
        reales(v, &[0.0, 0.0, a[0], a[1], b[0], b[1], 0.0, 0.0]);
        v.extend([1, 0, 0, 0, 1, 0, 0, 0, 0xa0, 0xa0, 0xa0, 0]);
        v.extend([0u8; 20]);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_seccion_i_se_lee_con_sus_medidas_y_su_material() {
        let mut v = Vec::new();
        sintetico::seccion(
            &mut v,
            "HE550B",
            1,
            1,
            [550.0, 300.0, 29.0, 15.0, 27.0, 15.0, 300.0, 29.0],
            1,
        );
        let s = seccion(&v[2 + 12 + 4..]).unwrap();
        assert_eq!(s.nombre, "HE550B");
        assert_eq!(s.material, Some(1));
        assert_eq!(s.codigo, Some(1));
        assert_eq!(s.medidas[0], 550.0);
        assert_eq!(s.biblioteca.as_deref(), Some("Perfiles de prueba"));
        let (f, t) = forma(&s, false);
        assert_eq!(t, "I/Wide Flange");
        assert!(matches!(f, crate::Forma::I { h, b, .. } if h == 550.0 && b == 300.0));
        // Un tubo con un espesor imposible: su círculo.
        let raro = SeccionCruda {
            nombre: "T".into(),
            material: None,
            codigo: Some(7),
            medidas: [100.0, 100.0, 80.0, 80.0, 0.0, 0.0, 0.0, 0.0],
            biblioteca: None,
        };
        assert!(matches!(forma(&raro, false).0, crate::Forma::Circular { d } if d == 100.0));
        // Hormigón rectangular, como lo dice el texto de ETABS.
        let r = SeccionCruda {
            codigo: Some(8),
            ..raro
        };
        assert_eq!(forma(&r, true).1, "Concrete Rectangular");
    }

    #[test]
    fn un_material_y_una_losa() {
        let mut v = Vec::new();
        sintetico::material(&mut v, "C30", 2, 1);
        assert_eq!(material(&v[2 + 16 + 4..]), Some(("C30".into(), Some(2))));
        let mut w = Vec::new();
        sintetico::propiedad_de_area(&mut w, "Losa20", 1, 1, 200.0, 1);
        let p = propiedad_de_area(&w[2 + 13 + 4..]).unwrap();
        assert_eq!(
            (p.nombre.as_str(), p.material, p.tipo, p.espesor),
            ("Losa20", Some(1), Some(1), Some(200.0))
        );
        assert_eq!(tipo_de_material(2), Some("Concrete"));
        assert_eq!(tipo_de_material(99), None);
    }

    #[test]
    fn apoyos_cargas_y_ejes() {
        let mut v = Vec::new();
        sintetico::apoyo(&mut v, [true, true, true, false, false, false]);
        assert_eq!(
            restriccion(&v[2 + 14 + 4..]),
            Some([true, true, true, false, false, false])
        );
        let mut w = Vec::new();
        sintetico::carga_de_nudo(&mut w, 3, [10.0, 0.0, -5.0, 0.0, 0.0, 0.0]);
        assert_eq!(
            carga_de_nudo(&w[2 + 14 + 4..]),
            Some((3, [10.0, 0.0, -5.0, 0.0, 0.0, 0.0]))
        );
        let mut x = Vec::new();
        sintetico::carga_de_area(&mut x, 2, 6, -0.002);
        assert_eq!(carga_de_area(&x[2 + 16 + 4..]), Some((2, 6, -0.002)));
        let mut y = Vec::new();
        sintetico::eje(&mut y, "A", [0.0, -500.0], [0.0, 9500.0], 1);
        assert_eq!(
            eje(&y[2 + 5 + 4..]),
            Some(("A".into(), [0.0, -500.0, 0.0, 9500.0]))
        );
        // Lo que no es: nada.
        assert_eq!(restriccion(&[0u8; 20]), None);
        assert_eq!(carga_de_area(&[0u8; 40]), None);
        assert_eq!(eje(&[0u8; 80]), None);
    }
}
