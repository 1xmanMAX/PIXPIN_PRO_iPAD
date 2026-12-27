//! **Mallas de escaner y de impresion** que ni el nucleo BIM ni iOS leen:
//! glTF y GLB, 3MF y OFF. Salen como piezas de triangulos con su color, y si
//! llevan foto, con el color de la foto en cada vertice.

use std::io::Read;
use std::path::Path;

use serde_json::Value;

use crate::bytes::{Tipo, linea};

/// Una pieza: `posiciones` y `normales` de tres en tres, los triangulos y el
/// color (RGBA de 0 a 1), o uno por vertice (RGBA de 0 a 255).
#[derive(Debug, Clone, Default)]
pub struct Pieza {
    pub nombre: String,
    pub posiciones: Vec<f32>,
    pub normales: Vec<f32>,
    pub indices: Vec<u32>,
    pub color: [f32; 4],
    pub colores: Vec<u8>,
}

pub const EXTENSIONES: &[&str] = &["gltf", "glb", "3mf", "off"];

/// Las piezas y si lo de arriba es la Y (en glTF) o la Z.
pub fn leer(ruta: &Path) -> Result<(Vec<Pieza>, bool), String> {
    let b = std::fs::read(ruta).map_err(|e| e.to_string())?;
    let ext = ruta.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let (p, y) = match ext.as_str() {
        "gltf" | "glb" => (gltf(&b, ruta.parent())?, true),
        "3mf" => (tresmf(&b)?, false),
        "off" => (off(&b)?, false),
        _ => return Err(format!("no se leen mallas .{ext}")),
    };
    let p: Vec<Pieza> = p.into_iter().filter(|p| !p.indices.is_empty()).collect();
    if p.is_empty() { Err("el modelo no tiene nada que dibujar".into()) } else { Ok((p, y)) }
}

type M4 = [f64; 16];

const IGUAL: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// Por columnas: `a` despues de `b`.
fn por(a: &M4, b: &M4) -> M4 {
    let mut m = [0.0; 16];
    for c in 0..4 {
        for f in 0..4 {
            m[c * 4 + f] = (0..4).map(|k| a[k * 4 + f] * b[c * 4 + k]).sum();
        }
    }
    m
}

fn lleva(m: &M4, p: [f64; 3], w: f64) -> [f32; 3] {
    [0, 1, 2].map(|f| (m[f] * p[0] + m[4 + f] * p[1] + m[8 + f] * p[2] + m[12 + f] * w) as f32)
}

/// Como giran las normales: los cofactores (vale con escalas distintas).
fn de_normales(m: &M4) -> M4 {
    let e = |c: usize, f: usize| m[c * 4 + f];
    let mut n = IGUAL;
    for c in 0..3 {
        for f in 0..3 {
            let (c1, c2, f1, f2) = ((c + 1) % 3, (c + 2) % 3, (f + 1) % 3, (f + 2) % 3);
            n[c * 4 + f] = e(c1, f1) * e(c2, f2) - e(c1, f2) * e(c2, f1);
        }
    }
    n
}

// ------------------------------------------------------------ glTF

struct Gltf<'a> {
    j: Value,
    buferes: Vec<std::borrow::Cow<'a, [u8]>>,
    carpeta: Option<&'a Path>,
}

fn base64(t: &str) -> Vec<u8> {
    let (mut o, mut v, mut n) = (Vec::with_capacity(t.len() * 3 / 4), 0u32, 0);
    for c in t.bytes() {
        let x = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        v = v << 6 | u32::from(x);
        n += 6;
        if n >= 8 {
            n -= 8;
            o.push((v >> n) as u8);
        }
    }
    o
}

/// Lo que dice una `uri`: dentro de ella o un fichero de al lado.
fn de_uri(uri: &str, carpeta: Option<&Path>) -> Result<Vec<u8>, String> {
    if let Some(d) = uri.strip_prefix("data:") {
        return Ok(base64(d.split_once(',').map_or("", |x| x.1)));
    }
    let nombre = uri.replace("%20", " ");
    // Solo de su carpeta: un fichero no manda leer fuera de ella.
    let r = Path::new(&nombre);
    if r.is_absolute() || r.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(format!("«{nombre}» esta fuera de su carpeta"));
    }
    carpeta
        .and_then(|c| std::fs::read(c.join(r)).ok())
        .ok_or_else(|| format!("le falta «{nombre}», que va aparte: comparte el .glb, que lo lleva todo dentro"))
}

fn entero(v: &Value, que: &str) -> Option<usize> {
    v.get(que)?.as_u64().map(|x| x as usize)
}

fn reales(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

impl Gltf<'_> {
    fn lista(&self, que: &str) -> &[Value] {
        self.j.get(que).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    fn vista(&self, i: usize) -> Option<(&[u8], Option<usize>)> {
        let v = self.lista("bufferViews").get(i)?;
        let b = self.buferes.get(entero(v, "buffer")?)?;
        let de = entero(v, "byteOffset").unwrap_or(0);
        Some((b.get(de..de.checked_add(entero(v, "byteLength")?)?)?, entero(v, "byteStride")))
    }

    /// Los numeros de un `accessor` y cuantos van por elemento. Los enteros
    /// normalizados, de 0 a 1.
    fn numeros(&self, i: usize) -> Option<(Vec<f64>, usize)> {
        let a = self.lista("accessors").get(i)?;
        let ancho = match a.get("type")?.as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let (t, tope) = match a.get("componentType")?.as_u64()? {
            5120 => (Tipo::I8, 127.0),
            5121 => (Tipo::U8, 255.0),
            5122 => (Tipo::I16, 32767.0),
            5123 => (Tipo::U16, 65535.0),
            5125 => (Tipo::U32, 1.0),
            5126 => (Tipo::F32, 1.0),
            _ => return None,
        };
        let k = if a.get("normalized").and_then(Value::as_bool) == Some(true) { 1.0 / tope } else { 1.0 };
        let n = entero(a, "count")?;
        let Some(v) = entero(a, "bufferView") else { return Some((vec![0.0; (n * ancho).min(1 << 26)], ancho)) };
        let (b, paso) = self.vista(v)?;
        let de = entero(a, "byteOffset").unwrap_or(0);
        let paso = paso.unwrap_or(ancho * t.ancho());
        if n > 0 && de + (n - 1) * paso + ancho * t.ancho() > b.len() {
            return None;
        }
        let mut s = Vec::with_capacity(n * ancho);
        for i in 0..n {
            for c in 0..ancho {
                s.push(t.leer(b, de + i * paso + c * t.ancho(), false) * k);
            }
        }
        Some((s, ancho))
    }

    fn foto(&self, textura: usize) -> Option<image::RgbaImage> {
        let t = self.lista("textures").get(textura)?;
        let i = entero(t, "source").or_else(|| entero(t.pointer("/extensions/EXT_texture_webp")?, "source"))?;
        let i = self.lista("images").get(i)?;
        let b = match entero(i, "bufferView") {
            Some(v) => self.vista(v)?.0.to_vec(),
            None => de_uri(i.get("uri")?.as_str()?, self.carpeta).ok()?,
        };
        let f = image::load_from_memory(&b).ok()?;
        // Para un color por vertice sobra con 2048.
        Some(if f.width().max(f.height()) > 2048 { f.thumbnail(2048, 2048) } else { f }.to_rgba8())
    }

    /// Lo que le toca a cada pieza.
    fn tope_al_partir(&self) -> usize {
        let piezas: usize = self.lista("meshes").iter().filter_map(|x| x.get("primitives")?.as_array().map(Vec::len)).sum();
        let puestas = self.lista("nodes").iter().filter(|n| n.get("mesh").is_some()).count();
        TOPE_AL_PARTIR / piezas.max(puestas).max(1)
    }

    fn pieza(&self, p: &Value, nombre: &str, m: &M4) -> Result<Option<Pieza>, String> {
        if p.pointer("/extensions/KHR_draco_mesh_compression").is_some() {
            return Err("este glTF va comprimido con Draco, que no se lee: guardalo sin comprimir".into());
        }
        let modo = p.get("mode").and_then(Value::as_u64).unwrap_or(4);
        let Some(at) = p.get("attributes") else { return Ok(None) };
        let Some((pos, 3)) = entero(at, "POSITION").and_then(|i| self.numeros(i)) else { return Ok(None) };
        let mut pos = pos;
        let n = pos.len() / 3;
        let todos: Vec<u32> = match entero(p, "indices") {
            Some(i) => self.numeros(i).map(|x| x.0.into_iter().map(|v| v as u32).collect()).unwrap_or_default(),
            None => (0..n as u32).collect(),
        };
        let mut indices: Vec<u32> = match modo {
            4 => todos,
            // Tiras y abanicos.
            5 => (2..todos.len())
                .flat_map(|i| {
                    let (a, b) = if i % 2 == 0 { (i - 2, i - 1) } else { (i - 1, i - 2) };
                    [todos[a], todos[b], todos[i]]
                })
                .collect(),
            6 => (2..todos.len()).flat_map(|i| [todos[0], todos[i - 1], todos[i]]).collect(),
            _ => return Ok(None),
        };
        indices.truncate(indices.len() / 3 * 3);
        if indices.iter().any(|i| *i as usize >= n) {
            return Err("un triangulo del glTF pide un vertice que no hay".into());
        }
        let tres = |v: &[f64], m: &M4, w: f64| -> Vec<f32> {
            v.chunks_exact(3).flat_map(|p| lleva(m, [p[0], p[1], p[2]], w)).collect()
        };
        let mat = entero(p, "material").and_then(|i| self.lista("materials").get(i));
        let pbr = mat.and_then(|m| m.get("pbrMetallicRoughness"));
        let base = reales(pbr.and_then(|p| p.get("baseColorFactor")));
        let mut color = [0.8, 0.8, 0.82, 1.0f32];
        if base.len() == 4 {
            color = [0, 1, 2, 3].map(|i| if i < 3 { a_pantalla(base[i]) } else { base[i] as f32 });
        }
        if mat.and_then(|m| m.get("alphaMode")).and_then(Value::as_str) != Some("BLEND") {
            color[3] = 1.0;
        }
        let mut colores = Vec::new();
        let mut normales = entero(at, "NORMAL").and_then(|i| self.numeros(i)).map(|x| x.0).filter(|x| x.len() == pos.len());
        if let Some((c, ancho)) = entero(at, "COLOR_0").and_then(|i| self.numeros(i)).filter(|c| c.0.len() == n * c.1 && c.1 >= 3) {
            for v in c.chunks_exact(ancho) {
                colores.extend([0, 1, 2].map(|i| (a_pantalla(v[i]) * 255.0) as u8));
                colores.push(255);
            }
        } else if let Some(t) = pbr.and_then(|p| p.get("baseColorTexture")) {
            let uv = entero(t, "texCoord").unwrap_or(0);
            let uv = entero(at, &format!("TEXCOORD_{uv}")).and_then(|i| self.numeros(i)).filter(|u| u.1 == 2 && u.0.len() == n * 2);
            if let (Some((mut uv, _)), Some(f)) = (uv, entero(t, "index").and_then(|i| self.foto(i))) {
                let (w, h) = f.dimensions();
                partir(&mut pos, &mut normales, &mut uv, &mut indices, (w, h), self.tope_al_partir());
                let dentro = |v: f64, n: u32| (((v - v.floor()) * f64::from(n)) as u32).min(n - 1);
                for q in uv.chunks_exact(2) {
                    let c = f.get_pixel(dentro(q[0], w), dentro(q[1], h)).0;
                    colores.extend([c[0], c[1], c[2], 255]);
                }
            }
        }
        Ok(Some(Pieza {
            nombre: nombre.into(),
            posiciones: tres(&pos, m, 1.0),
            normales: normales.map(|x| tres(&x, &de_normales(m), 0.0)).unwrap_or_default(),
            indices,
            color,
            colores,
        }))
    }

    fn nodo(&self, i: usize, de: &M4, hondo: usize, sale: &mut Vec<Pieza>) -> Result<(), String> {
        let Some(n) = self.lista("nodes").get(i).filter(|_| hondo < 64) else { return Ok(()) };
        let mut m = IGUAL;
        let suya = reales(n.get("matrix"));
        if suya.len() == 16 {
            m.copy_from_slice(&suya);
        } else {
            let (t, q, s) = (reales(n.get("translation")), reales(n.get("rotation")), reales(n.get("scale")));
            if let [x, y, z, w] = q[..] {
                m[0] = 1.0 - 2.0 * (y * y + z * z);
                m[1] = 2.0 * (x * y + z * w);
                m[2] = 2.0 * (x * z - y * w);
                m[4] = 2.0 * (x * y - z * w);
                m[5] = 1.0 - 2.0 * (x * x + z * z);
                m[6] = 2.0 * (y * z + x * w);
                m[8] = 2.0 * (x * z + y * w);
                m[9] = 2.0 * (y * z - x * w);
                m[10] = 1.0 - 2.0 * (x * x + y * y);
            }
            for (c, k) in s.iter().take(3).enumerate() {
                (0..3).for_each(|f| m[c * 4 + f] *= k);
            }
            for (f, k) in t.iter().take(3).enumerate() {
                m[12 + f] = *k;
            }
        }
        let m = por(de, &m);
        if let Some(malla) = entero(n, "mesh").and_then(|i| self.lista("meshes").get(i)) {
            let nombre = [n, malla].iter().find_map(|v| v.get("name")?.as_str()).unwrap_or("");
            for p in malla.get("primitives").and_then(Value::as_array).into_iter().flatten() {
                sale.extend(self.pieza(p, nombre, &m)?);
            }
        }
        for h in n.get("children").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64) {
            self.nodo(h as usize, &m, hondo + 1, sale)?;
        }
        Ok(())
    }
}

/// Los factores de glTF van en luz, no en lo que se ve.
/// Hasta cuantos triangulos se parten entre todas las piezas con foto.
const TOPE_AL_PARTIR: usize = 600_000;

/// **Que la foto se vea**: el color va en los vertices, y en una cara grande
/// la foto se perderia. Cada triangulo se parte en cuatro, todos a la vez (sin
/// grietas), hasta que un lado cubre unos tres pixeles de la foto.
fn partir(pos: &mut Vec<f64>, normales: &mut Option<Vec<f64>>, uv: &mut Vec<f64>, indices: &mut Vec<u32>, (w, h): (u32, u32), tope: usize) {
    loop {
        let caras = indices.len() / 3;
        if caras == 0 || caras * 4 > tope {
            return;
        }
        let lado = |a: u32, b: u32| {
            let (a, b) = (a as usize * 2, b as usize * 2);
            ((uv[a] - uv[b]) * f64::from(w)).hypot((uv[a + 1] - uv[b + 1]) * f64::from(h))
        };
        let largo: f64 = indices.chunks_exact(3).map(|t| lado(t[0], t[1]) + lado(t[1], t[2]) + lado(t[2], t[0])).sum();
        // Al reves: un numero raro tambien para.
        if !(largo.is_finite() && largo / (caras * 3) as f64 > 3.0) {
            return;
        }
        let mut medios = std::collections::HashMap::with_capacity(caras * 2);
        let mut medio = |a: u32, b: u32| {
            *medios.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (i, j) = (a as usize, b as usize);
                let mitad = |v: &mut Vec<f64>, n: usize| (0..n).for_each(|k| v.push((v[i * n + k] + v[j * n + k]) / 2.0));
                mitad(pos, 3);
                mitad(uv, 2);
                if let Some(v) = normales.as_mut() {
                    mitad(v, 3);
                }
                (pos.len() / 3 - 1) as u32
            })
        };
        *indices = indices
            .chunks_exact(3)
            .flat_map(|t| {
                let (a, b, c) = (t[0], t[1], t[2]);
                let (ab, bc, ca) = (medio(a, b), medio(b, c), medio(c, a));
                [a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca]
            })
            .collect();
    }
}

fn a_pantalla(v: f64) -> f32 {
    let v = v.clamp(0.0, 1.0);
    (if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) as f32
}

fn gltf(b: &[u8], carpeta: Option<&Path>) -> Result<Vec<Pieza>, String> {
    let (json, dentro) = if b.starts_with(b"glTF") {
        let (mut i, mut json, mut bin) = (12, &b[..0], None);
        while let Some(c) = b.get(i..i + 8) {
            let n = crate::bytes::u32_en(c, 0) as usize;
            let d = b.get(i + 8..(i + 8).saturating_add(n)).ok_or("el GLB esta cortado")?;
            match &c[4..8] {
                b"JSON" => json = d,
                b"BIN\0" if bin.is_none() => bin = Some(d),
                _ => {}
            }
            i += 8 + n;
        }
        (json, bin)
    } else {
        (b, None)
    };
    let j: Value = serde_json::from_slice(json).map_err(|e| format!("el glTF no se entiende: {e}"))?;
    let mut buferes = Vec::new();
    for v in j.get("buffers").and_then(Value::as_array).into_iter().flatten() {
        buferes.push(match (v.get("uri").and_then(Value::as_str), dentro) {
            (Some(u), _) => std::borrow::Cow::Owned(de_uri(u, carpeta)?),
            (None, Some(d)) => std::borrow::Cow::Borrowed(d),
            _ => return Err("al glTF le faltan sus datos".into()),
        });
    }
    if j.get("extensionsRequired").and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| x == "EXT_meshopt_compression")) {
        return Err("este glTF va comprimido con meshopt, que no se lee: guardalo sin comprimir".into());
    }
    let g = Gltf { j, buferes, carpeta };
    let mut sale = Vec::new();
    let escena = entero(&g.j, "scene").unwrap_or(0);
    match g.lista("scenes").get(escena).and_then(|e| e.get("nodes")).and_then(Value::as_array) {
        Some(n) => {
            for i in n.iter().filter_map(Value::as_u64) {
                g.nodo(i as usize, &IGUAL, 0, &mut sale)?;
            }
        }
        None => {
            for i in 0..g.lista("nodes").len() {
                g.nodo(i, &IGUAL, 63, &mut sale)?;
            }
        }
    }
    Ok(sale)
}

// ------------------------------------------------------------- 3MF

fn tresmf(b: &[u8]) -> Result<Vec<Pieza>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(|_| "no es un 3MF")?;
    let nombres: Vec<String> = z.file_names().filter(|n| n.to_ascii_lowercase().ends_with(".model")).map(String::from).collect();
    let mut sale = Vec::new();
    for n in nombres {
        let mut t = String::new();
        z.by_name(&n)
            .map_err(|e| e.to_string())?
            .take(1 << 30)
            .read_to_string(&mut t)
            .map_err(|_| "el 3MF esta roto")?;
        let d = roxmltree::Document::parse(&t).map_err(|e| format!("el 3MF no se entiende: {e}"))?;
        let raiz = d.root_element();
        let nodos = |que: &'static str| raiz.descendants().filter(move |x| x.tag_name().name() == que);
        // De milimetros (lo suyo) a metros.
        let k = match raiz.attribute("unit") {
            Some("micron") => 1e-6,
            Some("centimeter") => 0.01,
            Some("inch") => 0.0254,
            Some("foot") => 0.3048,
            Some("meter") => 1.0,
            _ => 0.001,
        };
        let real = |x: roxmltree::Node, a: &str| x.attribute(a).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        // Los que se ponen, y con que matriz (las doce van por filas de cuatro).
        let puestos: Vec<(String, M4)> = nodos("item")
            .map(|i| (i.attribute("objectid").unwrap_or("").to_string(), matriz3mf(i.attribute("transform"))))
            .collect();
        let partes: Vec<(String, String, M4)> = nodos("component")
            .filter_map(|c| {
                let de = c.ancestors().find(|a| a.tag_name().name() == "object")?.attribute("id")?;
                Some((de.to_string(), c.attribute("objectid")?.to_string(), matriz3mf(c.attribute("transform"))))
            })
            .collect();
        for o in nodos("object") {
            let id = o.attribute("id").unwrap_or("");
            let v: Vec<[f64; 3]> = o
                .descendants()
                .filter(|x| x.tag_name().name() == "vertex")
                .map(|x| [real(x, "x"), real(x, "y"), real(x, "z")])
                .collect();
            let indices: Vec<u32> = o
                .descendants()
                .filter(|x| x.tag_name().name() == "triangle")
                .map(|x| ["v1", "v2", "v3"].map(|a| real(x, a) as u32))
                .filter(|t| t.iter().all(|i| (*i as usize) < v.len()))
                .flatten()
                .collect();
            if indices.is_empty() {
                continue;
            }
            let mut donde: Vec<M4> = puestos.iter().filter(|p| p.0 == id).map(|p| p.1).collect();
            for (de, cual, m) in partes.iter().filter(|p| p.1 == id) {
                let _ = cual;
                donde.extend(puestos.iter().filter(|p| p.0 == *de).map(|p| por(&p.1, m)));
            }
            if donde.is_empty() && puestos.is_empty() {
                donde.push(IGUAL);
            }
            for m in donde {
                sale.push(Pieza {
                    nombre: o.attribute("name").unwrap_or("").into(),
                    posiciones: v.iter().flat_map(|p| lleva(&m, *p, 1.0).map(|x| (f64::from(x) * k) as f32)).collect(),
                    indices: indices.clone(),
                    color: [0.8, 0.8, 0.82, 1.0],
                    ..Pieza::default()
                });
            }
        }
    }
    Ok(sale)
}

fn matriz3mf(t: Option<&str>) -> M4 {
    let v: Vec<f64> = t.unwrap_or("").split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if v.len() != 12 {
        return IGUAL;
    }
    let mut m = IGUAL;
    for c in 0..4 {
        m[c * 4..c * 4 + 3].copy_from_slice(&v[c * 3..c * 3 + 3]);
    }
    m
}

// ------------------------------------------------------------- OFF

fn off(b: &[u8]) -> Result<Vec<Pieza>, String> {
    let mut v: Vec<Vec<f64>> = Vec::new();
    let mut q = b;
    let mut color = false;
    while !q.is_empty() {
        let (l, sigue) = linea(q);
        q = sigue;
        let l = String::from_utf8_lossy(l);
        let mut l = l.split('#').next().unwrap_or("").trim();
        if v.is_empty() {
            // «OFF», «COFF»... sola o delante de la cuenta.
            if let Some((antes, resto)) = l.split_once("OFF") {
                color |= antes.contains('C');
                l = resto.trim();
            }
        }
        if !l.is_empty() {
            v.push(l.split_whitespace().map(|x| x.parse().unwrap_or(f64::NAN)).collect());
        }
    }
    let cuenta = v.first().filter(|c| c.len() >= 2).ok_or("no es un OFF")?;
    let (n, caras) = (cuenta[0] as usize, cuenta[1] as usize);
    if v.len() < 1 + n + caras {
        return Err("el OFF esta cortado".into());
    }
    let mut p = Pieza { color: [0.8, 0.8, 0.82, 1.0], ..Pieza::default() };
    for f in &v[1..=n] {
        if f.len() < 3 {
            return Err("un vertice del OFF esta cortado".into());
        }
        p.posiciones.extend(f[..3].iter().map(|x| *x as f32));
        if color && f.len() >= 6 {
            let c = &f[f.len() - if f.len() >= 7 { 4 } else { 3 }..];
            let k = if c.iter().all(|x| *x <= 1.0) { 255.0 } else { 1.0 };
            p.colores.extend([(c[0] * k) as u8, (c[1] * k) as u8, (c[2] * k) as u8, 255]);
        }
    }
    if p.colores.len() != n * 4 {
        p.colores.clear();
    }
    for f in &v[1 + n..1 + n + caras] {
        let k = f.first().copied().unwrap_or(0.0) as usize;
        if f.len() > k && f[1..=k].iter().all(|i| *i >= 0.0 && (*i as usize) < n) {
            for i in 2..k {
                p.indices.extend([f[1] as u32, f[i] as u32, f[i + 1] as u32]);
            }
        }
    }
    Ok(vec![p])
}
