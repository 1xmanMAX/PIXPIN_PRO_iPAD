//! `lcad-dump 3d`: el modelo 3D de un plano en OBJ (todo aplanado) o glTF
//! 2.0 (`.gltf` con el bufer incrustado o `.glb`), con los ejemplares de
//! los bloques como nodos que comparten malla. Para mirar el resultado.

use std::collections::HashMap;
use std::fmt::Write as _;

use lector_cad::geom::Matriz;
use lector_cad::tres_d::{Malla, Modelo3d};

/// Escribe el modelo en `ruta` segun su extension.
pub fn escribir(m: &Modelo3d, ruta: &str) -> Result<(), String> {
    let r = ruta.to_lowercase();
    let datos = if r.ends_with(".obj") {
        obj(m).into_bytes()
    } else if r.ends_with(".glb") {
        gltf(m, true)
    } else if r.ends_with(".gltf") {
        gltf(m, false)
    } else {
        return Err("la salida tiene que ser .obj, .gltf o .glb".into());
    };
    std::fs::write(ruta, datos).map_err(|e| e.to_string())
}

/// OBJ con un grupo por entidad y el color como material (`usemtl cRRGGBB`).
fn obj(m: &Modelo3d) -> String {
    let mut s = String::new();
    let mut n = 1usize;
    for c in m.aplanar(usize::MAX) {
        let _ = writeln!(s, "o {}_{:X}", c.tipo, c.handle);
        let _ = writeln!(
            s,
            "usemtl c{:02x}{:02x}{:02x}",
            c.color[0], c.color[1], c.color[2]
        );
        for p in &c.malla.posiciones {
            let _ = writeln!(s, "v {} {} {}", p[0], p[1], p[2]);
        }
        for p in &c.malla.normales {
            let _ = writeln!(s, "vn {} {} {}", p[0], p[1], p[2]);
        }
        for t in c.malla.indices.chunks_exact(3) {
            let (a, b, d) = (t[0] as usize + n, t[1] as usize + n, t[2] as usize + n);
            let _ = writeln!(s, "f {a}//{a} {b}//{b} {d}//{d}");
        }
        n += c.malla.posiciones.len();
    }
    s
}

fn base64(d: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let x = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for k in 0..4 {
            if k <= c.len() {
                s.push(A[((x >> (18 - 6 * k)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Matriz afin 3x4 a la 4x4 de glTF (por columnas).
fn columnas(m: &Matriz) -> [f64; 16] {
    let a = &m.0;
    [
        a[0][0], a[1][0], a[2][0], 0.0, a[0][1], a[1][1], a[2][1], 0.0, a[0][2], a[1][2], a[2][2],
        0.0, a[0][3], a[1][3], a[2][3], 1.0,
    ]
}

/// glTF: una malla por (malla del modelo, color), un nodo por parte o
/// ejemplar; Z arriba pasa a Y arriba en el nodo raiz, centrado en la caja.
fn gltf(m: &Modelo3d, glb: bool) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let mut vistas = Vec::new();
    let mut accesores = Vec::new();
    let mut materiales: Vec<[u8; 4]> = Vec::new();
    let mut mallas_json = Vec::new();
    let mut nodos: Vec<String> = Vec::new();
    let mut raiz_hijos = Vec::new();
    let mut hechas: HashMap<(u32, [u8; 4]), usize> = HashMap::new();
    let centro = m
        .caja
        .map(|(a, b)| {
            [
                (a[0] + b[0]) / 2.0,
                (a[1] + b[1]) / 2.0,
                (a[2] + b[2]) / 2.0,
            ]
        })
        .unwrap_or([0.0; 3]);
    let mut subir = |bin: &mut Vec<u8>, datos: &[u8], destino: u32| -> usize {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let ini = bin.len();
        bin.extend_from_slice(datos);
        vistas.push(format!(
            r#"{{"buffer":0,"byteOffset":{ini},"byteLength":{},"target":{destino}}}"#,
            datos.len()
        ));
        vistas.len() - 1
    };
    let mut malla_gltf = |malla: &Malla, color: [u8; 4], bin: &mut Vec<u8>| -> usize {
        let mut p = Vec::with_capacity(malla.posiciones.len() * 12);
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for x in &malla.posiciones {
            for k in 0..3 {
                let v = x[k] as f32;
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
                p.extend_from_slice(&v.to_le_bytes());
            }
        }
        let mut nn = Vec::with_capacity(malla.normales.len() * 12);
        for x in &malla.normales {
            for v in x {
                nn.extend_from_slice(&(*v as f32).to_le_bytes());
            }
        }
        let mut ii = Vec::with_capacity(malla.indices.len() * 4);
        for i in &malla.indices {
            ii.extend_from_slice(&i.to_le_bytes());
        }
        let vp = subir(bin, &p, 34962);
        let vn = subir(bin, &nn, 34962);
        let vi = subir(bin, &ii, 34963);
        let n = malla.posiciones.len();
        accesores.push(format!(
            r#"{{"bufferView":{vp},"componentType":5126,"count":{n},"type":"VEC3","min":[{},{},{}],"max":[{},{},{}]}}"#,
            lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
        ));
        accesores.push(format!(
            r#"{{"bufferView":{vn},"componentType":5126,"count":{n},"type":"VEC3"}}"#
        ));
        accesores.push(format!(
            r#"{{"bufferView":{vi},"componentType":5125,"count":{},"type":"SCALAR"}}"#,
            malla.indices.len()
        ));
        let a = accesores.len() - 3;
        let mat = match materiales.iter().position(|c| *c == color) {
            Some(k) => k,
            None => {
                materiales.push(color);
                materiales.len() - 1
            }
        };
        mallas_json.push(format!(
            r#"{{"primitives":[{{"attributes":{{"POSITION":{a},"NORMAL":{}}},"indices":{},"material":{mat}}}]}}"#,
            a + 1,
            a + 2
        ));
        mallas_json.len() - 1
    };
    m.recorrer(&mut |parte, t, _, color| {
        let Some(base) = m.mallas.get(parte.malla as usize) else {
            return;
        };
        if base.vacia() {
            return;
        }
        let k = match hechas.get(&(parte.malla, color)) {
            Some(k) => *k,
            None => {
                let k = malla_gltf(base, color, &mut bin);
                hechas.insert((parte.malla, color), k);
                k
            }
        };
        let c = columnas(t);
        let txt: Vec<String> = c.iter().map(|x| format!("{x}")).collect();
        nodos.push(format!(
            r#"{{"name":"{}_{:X}","mesh":{k},"matrix":[{}]}}"#,
            parte.tipo,
            parte.handle,
            txt.join(",")
        ));
        raiz_hijos.push(nodos.len() - 1);
    });
    // Raiz: Z arriba a Y arriba, y el centro de la caja al origen.
    let raiz = format!(
        r#"{{"name":"modelo","children":[{}],"matrix":[1,0,0,0, 0,0,-1,0, 0,1,0,0, {},{},{},1]}}"#,
        raiz_hijos
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(","),
        -centro[0],
        -centro[2],
        centro[1]
    );
    nodos.push(raiz);
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let mats: Vec<String> = materiales
        .iter()
        .map(|c| {
            format!(
                r#"{{"pbrMetallicRoughness":{{"baseColorFactor":[{},{},{},{}],"metallicFactor":0,"roughnessFactor":0.8}},"doubleSided":true{}}}"#,
                f32::from(c[0]) / 255.0,
                f32::from(c[1]) / 255.0,
                f32::from(c[2]) / 255.0,
                f32::from(c[3]) / 255.0,
                if c[3] < 255 { r#","alphaMode":"BLEND""# } else { "" }
            )
        })
        .collect();
    let buffer = if glb {
        format!(r#"{{"byteLength":{}}}"#, bin.len())
    } else {
        format!(
            r#"{{"byteLength":{},"uri":"data:application/octet-stream;base64,{}"}}"#,
            bin.len(),
            base64(&bin)
        )
    };
    let json = format!(
        r#"{{"asset":{{"version":"2.0","generator":"lcad-dump (lector-cad)"}},"scene":0,"scenes":[{{"nodes":[{}]}}],"nodes":[{}],"meshes":[{}],"materials":[{}],"accessors":[{}],"bufferViews":[{}],"buffers":[{}]}}"#,
        nodos.len() - 1,
        nodos.join(","),
        mallas_json.join(","),
        mats.join(","),
        accesores.join(","),
        vistas.join(","),
        buffer
    );
    if !glb {
        return json.into_bytes();
    }
    let mut j = json.into_bytes();
    while j.len() % 4 != 0 {
        j.push(b' ');
    }
    let mut r = Vec::with_capacity(28 + j.len() + bin.len());
    r.extend_from_slice(b"glTF");
    r.extend_from_slice(&2u32.to_le_bytes());
    r.extend_from_slice(&((28 + j.len() + bin.len()) as u32).to_le_bytes());
    r.extend_from_slice(&(j.len() as u32).to_le_bytes());
    r.extend_from_slice(b"JSON");
    r.extend_from_slice(&j);
    r.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    r.extend_from_slice(b"BIN\0");
    r.extend_from_slice(&bin);
    r
}
