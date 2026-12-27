use std::io::Cursor;
use std::path::PathBuf;

use super::*;

fn muestra(n: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/muestras").join(n)
}

const TODOS: usize = 10_000_000;

/// Los puntos de vuelta en las coordenadas del fichero y en orden.
fn ordenados(n: &Nube) -> Vec<[i64; 7]> {
    let mut v: Vec<[i64; 7]> = (0..n.puntos.len())
        .map(|i| {
            let p = [0, 1, 2].map(|e| ((f64::from(n.puntos[i][e]) + n.origen[e]) * 20.0).round() as i64);
            let c = n.colores[i].map(i64::from);
            [p[0], p[1], p[2], c[0], c[1], c[2], i64::from(n.clases[i])]
        })
        .collect();
    v.sort_unstable();
    v
}

/// Lo mismo, leido por la biblioteca `las`.
fn con_las(b: &[u8], corto: bool) -> Vec<[i64; 7]> {
    let mut l = ::las::Reader::new(Cursor::new(b.to_vec())).unwrap();
    let mut v: Vec<[i64; 7]> = l
        .points()
        .map(|p| {
            let p = p.unwrap();
            let c = p.color.map_or([200; 3], |c| {
                [c.red, c.green, c.blue].map(|v| i64::from(if corto { v } else { v >> 8 }))
            });
            let e = [p.x, p.y, p.z].map(|v| (v * 20.0).round() as i64);
            [e[0], e[1], e[2], c[0], c[1], c[2], i64::from(u8::from(p.classification))]
        })
        .collect();
    v.sort_unstable();
    v
}

fn iguales(a: &[[i64; 7]], b: &[[i64; 7]], que: &str) {
    assert_eq!(a.len(), b.len(), "{que}");
    for (x, y) in a.iter().zip(b) {
        // La posicion pasa por un f32: puede bailar en el ultimo decimal.
        assert!((0..3).all(|e| (x[e] - y[e]).abs() <= 1), "{que}: {x:?} {y:?}");
    }
    let col = |v: &[[i64; 7]]| {
        let mut c: Vec<[i64; 4]> = v.iter().map(|p| [p[3], p[4], p[5], p[6]]).collect();
        c.sort_unstable();
        c
    };
    assert!(col(a) == col(b), "{que}: el color o la clase no son los mismos");
}

#[test]
fn los_las_y_laz_de_verdad_dan_lo_mismo_que_otra_biblioteca() {
    for n in [
        "autzen.las",
        "autzen.laz",
        "autzen.copc.laz",
        "extrabytes.laz",
        "32-1-472-150-76.laz",
        "simple.laz",
        "1_4_w_evlr.laz",
        "point-time-1.4.las.laz",
    ] {
        let b = std::fs::read(muestra(n)).unwrap();
        let nube = leer_bytes(&b, "laz", TODOS).unwrap_or_else(|e| panic!("{n}: {e}"));
        let todos = con_las(&b, false);
        let mayor = todos.iter().map(|p| p[3].max(p[4]).max(p[5])).max().unwrap();
        let mut suyos = if mayor == 0 { con_las(&b, true) } else { todos };
        if !nube.con_color {
            suyos.iter_mut().for_each(|p| p[3..6].fill(200));
        }
        iguales(&ordenados(&nube), &suyos, n);
    }
}

/// Un LAZ de cada formato, con varios trozos, retornos y canales.
#[test]
fn los_laz_de_cada_formato() {
    for (formato, version) in [(0u8, (1, 2)), (1, (1, 2)), (2, (1, 2)), (3, (1, 2)), (6, (1, 4)), (7, (1, 4))] {
        let mut c = ::las::Builder::from(version);
        c.point_format = ::las::point::Format::new(formato).unwrap();
        c.point_format.is_compressed = true;
        let b = {
            let mut w = ::las::Writer::new(Cursor::new(Vec::new()), c.into_header().unwrap()).unwrap();
            let mut s = 7u64;
            let mut azar = || {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                s
            };
            for i in 0..120_000u32 {
                let r = azar();
                let cuantos = (r % 5 + 1) as u8;
                let mut p = ::las::Point {
                    x: f64::from(i % 400) * 0.25 + (r % 7) as f64 * 0.01,
                    y: f64::from(i / 400) * 0.25,
                    z: (f64::from(i) * 0.01).sin() * 8.0 + (r >> 8) as u8 as f64 * 0.01,
                    intensity: (r >> 16) as u16,
                    return_number: (r >> 40) as u8 % cuantos + 1,
                    number_of_returns: cuantos,
                    classification: ::las::point::Classification::new((r >> 50) as u8 % 6 + 1).unwrap(),
                    scanner_channel: if formato >= 6 { (r >> 30) as u8 % 4 } else { 0 },
                    user_data: (r >> 20) as u8 & 3,
                    point_source_id: (i / 5000) as u16,
                    ..::las::Point::default()
                };
                if c_tiene(formato, "hora") {
                    // A saltos, para pasar por todos sus casos.
                    p.gps_time = Some(f64::from(i / 3) * 1e-5 + if r % 997 == 0 { (r % 1000) as f64 } else { 0.0 });
                }
                if c_tiene(formato, "color") {
                    let g = (i % 65_000) as u16;
                    p.color = Some(if r % 9 == 0 { ::las::Color::new(g, g, g) } else { ::las::Color::new(g, (r >> 5) as u16, g / 2) });
                }
                w.write_point(p).unwrap();
            }
            w.close().unwrap();
            w.into_inner().unwrap().into_inner()
        };
        let n = leer_bytes(&b, "laz", TODOS).unwrap();
        assert_eq!((n.formato, n.total, n.puntos.len()), ("LAZ", 120_000, 120_000), "formato {formato}");
        iguales(&ordenados(&n), &con_las(&b, false), &format!("formato {formato}"));
        // Con menos sitio, repartidos: la nube ocupa lo mismo.
        let p = leer_bytes(&b, "laz", 5_000).unwrap();
        assert_eq!((p.total, p.puntos.len()), (120_000, 5_000));
        assert!((p.caja[3] - n.caja[3] + (p.origen[0] - n.origen[0]) as f32).abs() < 2.0);
    }
}

fn c_tiene(f: u8, que: &str) -> bool {
    match que {
        "hora" => matches!(f, 1 | 3 | 6 | 7),
        _ => matches!(f, 2 | 3 | 7),
    }
}

#[test]
fn los_e57_dan_lo_mismo_que_otra_biblioteca() {
    for n in ["tinyCartesianFloatRgb.e57", "scaled_integer_intensity.e57", "integer_intensity.e57", "bunnyInt21.e57"] {
        let nube = leer(&muestra(n), TODOS).unwrap_or_else(|e| panic!("{n}: {e}"));
        let mut l = ::e57::E57Reader::from_file(muestra(n)).unwrap();
        let mut suyos = Vec::new();
        for pc in l.pointclouds() {
            for p in l.pointcloud_simple(&pc).unwrap() {
                let p = p.unwrap();
                if let ::e57::CartesianCoordinate::Valid { x, y, z } = p.cartesian {
                    suyos.push([x, y, z].map(|v| (v * 1000.0).round() as i64));
                }
            }
        }
        let mut mios: Vec<[i64; 3]> = nube
            .puntos
            .iter()
            .map(|p| [0, 1, 2].map(|e| ((f64::from(p[e]) + nube.origen[e]) * 1000.0).round() as i64))
            .collect();
        assert_eq!(mios.len(), suyos.len(), "{n}");
        // Eje a eje: con el redondeo, dos casi iguales pueden cambiar de orden.
        for e in 0..3 {
            suyos.sort_unstable_by_key(|p| p[e]);
            mios.sort_unstable_by_key(|p| p[e]);
            assert!(mios.iter().zip(&suyos).all(|(a, b)| (a[e] - b[e]).abs() <= 1), "{n}, eje {e}");
        }
    }
    assert!(leer(&muestra("tinyCartesianFloatRgb.e57"), TODOS).unwrap().con_color);
}

#[test]
fn los_pcd_de_texto_y_comprimidos() {
    let n = leer(&muestra("bunny.pcd"), TODOS).unwrap();
    assert_eq!(n.puntos.len(), 397);
    let n = leer(&muestra("milk.pcd"), TODOS).unwrap();
    assert!(n.puntos.len() == 13_704 && !n.con_color);
    // Uno binario hecho a mano, con el color en un float.
    let mut b = b"VERSION 0.7\nFIELDS x y z rgb\nSIZE 4 4 4 4\nTYPE F F F F\nCOUNT 1 1 1 1\nWIDTH 2\nHEIGHT 1\nPOINTS 2\nDATA binary\n".to_vec();
    for p in [[1.0f32, 2.0, 3.0], [4.0, 5.0, 6.0]] {
        p.iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend(0x00_FF_80_01u32.to_le_bytes());
    }
    let n = leer_bytes(&b, "pcd", 10).unwrap();
    assert_eq!((n.puntos.len(), n.colores[0]), (2, [255, 128, 1]));
}

#[test]
fn los_ply_de_texto_binarios_y_splats() {
    let t = b"ply\nformat ascii 1.0\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n0 0 0 255 0 0\n1 2 3 0 255 0\n";
    let n = leer_bytes(t, "ply", 10).unwrap();
    assert_eq!((n.formato, n.puntos.len(), n.con_color), ("PLY", 2, true));
    assert!(!ply::tiene_caras(t));
    let mut b = b"ply\nformat binary_big_endian 1.0\nelement vertex 1\nproperty double x\nproperty double y\nproperty double z\nproperty float f_dc_0\nproperty float f_dc_1\nproperty float f_dc_2\nproperty float opacity\nend_header\n".to_vec();
    [500_000.5f64, 8.0, 9.0].iter().for_each(|v| b.extend(v.to_be_bytes()));
    [10.0f32, 0.0, -10.0, 3.0].iter().for_each(|v| b.extend(v.to_be_bytes()));
    let n = leer_bytes(&b, "ply", 10).unwrap();
    assert_eq!((n.formato, n.colores[0]), ("Splats", [255, 127, 0]));
    assert_eq!(f64::from(n.puntos[0][0]) + n.origen[0], 500_000.5);
    assert!(ply::tiene_caras(b"ply\nformat ascii 1.0\nelement vertex 3\nelement face 1\nend_header\n"));
}

#[test]
fn los_de_texto_saben_que_es_cada_columna() {
    let n = leer_bytes(b"X Y Z R G B\n1 2 3 10 20 30\n4 5 6 250 20 30\n", "xyz", 10).unwrap();
    assert_eq!((n.puntos.len(), n.con_color), (2, true));
    let n = leer_bytes(b"2\n1.5 2 3 -100 10 20 30\n4 5 6 900 250 20 30\n", "pts", 10).unwrap();
    assert!(n.con_color && n.con_intensidad && n.puntos.len() == 2);
    // Tres columnas con negativos son la normal, no un color.
    let n = leer_bytes(b"1 2 3 0.5 -0.5 0.7\n2 2 3 0.1 -0.5 0.7\n", "xyz", 10).unwrap();
    assert!(!n.con_color);
    // Una estacion a (100, 0, 0), girada 90 grados.
    let n = leer_bytes(
        b"1\n2\n100 0 0\n0 1 0\n-1 0 0\n0 0 1\n0 1 0 0\n-1 0 0 0\n0 0 1 0\n100 0 0 1\n1 0 0 0.5 255 0 0\n0 0 0 0.5 0 0 0\n",
        "ptx",
        10,
    )
    .unwrap();
    assert_eq!(n.puntos.len(), 1);
    let p = [0, 1, 2].map(|e| f64::from(n.puntos[0][e]) + n.origen[e]);
    assert_eq!(p, [100.0, 1.0, 0.0]);
}

#[test]
fn los_splat() {
    let mut b = Vec::new();
    for a in [255u8, 3] {
        [1.0f32, 2.0, 3.0, 0.1, 0.1, 0.1].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend([200, 100, 50, a, 128, 128, 128, 128]);
    }
    let n = leer_bytes(&b, "splat", 10).unwrap();
    // El casi transparente no sale.
    assert_eq!((n.puntos.len(), n.colores[0]), (1, [200, 100, 50]));
}

#[test]
fn las_mallas() {
    let (p, y) = malla::leer(&muestra("BoxTextured.glb")).unwrap();
    let n = p[0].posiciones.len() / 3;
    assert!(y && p.len() == 1 && p[0].indices.iter().all(|i| (*i as usize) < n));
    assert_eq!((p[0].colores.len(), p[0].normales.len()), (n * 4, n * 3), "con el color de su foto");
    // Las esquinas son grises; el dibujo de la foto solo sale partiendo la cara.
    assert!(n > 24 && p[0].colores.chunks_exact(4).any(|c| c[0].abs_diff(c[2]) > 60));
    // Partir no mueve nada: el mismo cubo y la misma superficie.
    let v = |i: u32| [0, 1, 2].map(|k| f64::from(p[0].posiciones[i as usize * 3 + k]));
    let area: f64 = p[0].indices.chunks_exact(3).map(|t| {
        let (a, b, c) = (v(t[0]), v(t[1]), v(t[2]));
        let (d, e) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
        let x = [d[1] * e[2] - d[2] * e[1], d[2] * e[0] - d[0] * e[2], d[0] * e[1] - d[1] * e[0]];
        x.iter().map(|k| k * k).sum::<f64>().sqrt() / 2.0
    }).sum();
    assert!((area - 6.0).abs() < 1e-3, "{area}");
    let (p, _) = malla::leer(&muestra("BoxVertexColors.glb")).unwrap();
    assert!(!p[0].colores.is_empty());
    let d = std::env::temp_dir().join(format!("lector-nubes-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.off"), "OFF\n4 1 0\n0 0 0\n1 0 0\n1 1 0\n0 1 0\n4 0 1 2 3\n").unwrap();
    let (p, y) = malla::leer(&d.join("a.off")).unwrap();
    assert!(!y && p[0].indices == [0, 1, 2, 0, 2, 3]);
    {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::fs::File::create(d.join("a.3mf")).unwrap());
        z.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(br#"<model unit="millimeter" xmlns="x"><resources><object id="1"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1000" y="0" z="0"/><vertex x="0" y="1000" z="0"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 2000 0 0"/></build></model>"#).unwrap();
        z.finish().unwrap();
    }
    let (p, _) = malla::leer(&d.join("a.3mf")).unwrap();
    assert_eq!(p[0].posiciones[..6], [2.0, 0.0, 0.0, 3.0, 0.0, 0.0]);
    std::fs::remove_dir_all(&d).unwrap();
}

/// Un fichero roto da un error o lo que se pueda, nunca un cierre.
#[test]
fn los_rotos_no_cierran_la_app() {
    for f in std::fs::read_dir(muestra("")).unwrap() {
        let r = f.unwrap().path();
        let ext = extension(&r);
        let b = std::fs::read(&r).unwrap();
        let mut s = 99u64;
        for _ in 0..25 {
            let mut c = b.clone();
            for _ in 0..12 {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                let i = (s >> 8) as usize % c.len();
                c[i] = s as u8;
            }
            c.truncate(c.len() - (s >> 20) as usize % (c.len() / 2 + 1));
            if ext == "glb" {
                let t = std::env::temp_dir().join(format!("roto-{}.glb", std::process::id()));
                std::fs::write(&t, &c).unwrap();
                let _ = malla::leer(&t);
                let _ = std::fs::remove_file(&t);
            } else {
                let _ = leer_bytes(&c, &ext, 1000);
            }
        }
    }
}

/// Un levantamiento no es una nube, aunque sean las mismas columnas.
#[test]
fn un_escaneo_no_es_un_levantamiento() {
    use crate::texto::es_escaneo;
    let filas = |f: &dyn Fn(usize) -> String| (0..60).map(f).collect::<Vec<_>>().join("\n");
    let color = filas(&|i| format!("{}.5 2.1 3.2 {} 20 30", i * 7 % 13, i));
    let numerado = filas(&|i| format!("{} 8000000.12 500000.5 {}.25", i + 1, 100 + i % 3));
    let con_codigo = filas(&|i| format!("{},8000000.12,500000.5,101.3,BUZON", i + 1));
    let pelado = filas(&|i| format!("{}.5 2.1 3.2", i * 7 % 13));
    assert!(es_escaneo(color.as_bytes(), false, 1_000));
    assert!(es_escaneo(format!("60\n{pelado}").as_bytes(), true, 1_000));
    assert!(!es_escaneo(numerado.as_bytes(), false, 9_000_000));
    assert!(!es_escaneo(con_codigo.as_bytes(), false, 9_000_000));
    assert!(!es_escaneo(pelado.as_bytes(), false, 1_000));
    assert!(es_escaneo(pelado.as_bytes(), false, 9_000_000));
    let cuadricula = filas(&|i| format!("{} 8000000 {}.25", 500_000 + i, i % 3));
    assert!(es_escaneo(cuadricula.as_bytes(), false, 9_000_000));
}
