//! **3D**: solidos ACIS escritos aqui (SAT y su version SAB), el modelo 3D
//! de un DXF con espesores, MESH e INSERT en 3D, el bufer «LC3D», y miles
//! de SAT/SAB rotos a proposito sin que nada se caiga.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::collections::HashMap;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};

use lector_cad::acis;
use lector_cad::tres_d::{self, Calidad, Opciones3d};
use lector_cad::{leer, DatosAcis, Opciones};

/// Un SAT 7.0 de una caja de `d` con las caras hacia fuera.
fn sat_caja(d: [f64; 3]) -> String {
    let v: Vec<[f64; 3]> = (0..8)
        .map(|i| {
            let (x, y, z) = (
                if i == 1 || i == 2 || i == 5 || i == 6 {
                    d[0]
                } else {
                    0.0
                },
                if i == 2 || i == 3 || i == 6 || i == 7 {
                    d[1]
                } else {
                    0.0
                },
                if i >= 4 { d[2] } else { 0.0 },
            );
            [x, y, z]
        })
        .collect();
    // Antihorarias vistas desde fuera, con su normal.
    let caras: [([usize; 4], [f64; 3]); 6] = [
        ([0, 3, 2, 1], [0.0, 0.0, -1.0]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
        ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
        ([1, 2, 6, 5], [1.0, 0.0, 0.0]),
        ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
        ([3, 0, 4, 7], [-1.0, 0.0, 0.0]),
    ];
    let mut aristas: Vec<(usize, usize)> = Vec::new();
    let mut de: HashMap<(usize, usize), usize> = HashMap::new();
    for (c, _) in &caras {
        for k in 0..4 {
            let (a, b) = (c[k], c[(k + 1) % 4]);
            let e = (a.min(b), a.max(b));
            if let std::collections::hash_map::Entry::Vacant(x) = de.entry(e) {
                x.insert(aristas.len());
                aristas.push(e);
            }
        }
    }
    // Indices de los registros.
    let (r_cara, r_lazo, r_co) = (3, 9, 15);
    let r_ar = r_co + 24;
    let r_ve = r_ar + 12;
    let r_pt = r_ve + 8;
    let r_pl = r_pt + 8;
    let r_rc = r_pl + 6;
    let mut s = String::from(
        "700 0 1 0\n@7 pruebas @8 ACIS 7.0 @24 Mon Jan 01 00:00:00 2026\n1 1e-06 1e-10\n",
    );
    s.push_str(&format!("body $-1 -1 $1 $-1 $-1 #\nlump $-1 -1 $-1 $2 $0 #\nshell $-1 -1 $-1 $-1 ${r_cara} $-1 $1 #\n"));
    for i in 0..6 {
        let sig = if i < 5 {
            format!("${}", r_cara + i + 1)
        } else {
            "$-1".into()
        };
        let _ = writeln!(
            s,
            "face $-1 -1 {sig} ${} $2 $-1 ${} forward single #",
            r_lazo + i,
            r_pl + i
        );
    }
    for i in 0..6 {
        let _ = writeln!(s, "loop $-1 -1 $-1 ${} ${} #", r_co + 4 * i, r_cara + i);
    }
    // Coaristas: la pareja es la otra cara que usa la arista.
    let mut usos: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, (c, _)) in caras.iter().enumerate() {
        for k in 0..4 {
            let e = de[&(c[k].min(c[(k + 1) % 4]), c[k].max(c[(k + 1) % 4]))];
            usos.entry(e).or_default().push(4 * i + k);
        }
    }
    for (i, (c, _)) in caras.iter().enumerate() {
        for k in 0..4 {
            let (a, b) = (c[k], c[(k + 1) % 4]);
            let e = de[&(a.min(b), a.max(b))];
            let yo = 4 * i + k;
            let pareja = usos[&e].iter().find(|&&x| x != yo).unwrap();
            let sentido = if a < b { "forward" } else { "reversed" };
            let _ = writeln!(
                s,
                "coedge $-1 -1 ${} ${} ${} ${} {sentido} ${} $-1 #",
                r_co + 4 * i + (k + 1) % 4,
                r_co + 4 * i + (k + 3) % 4,
                r_co + pareja,
                r_ar + e,
                r_lazo + i
            );
        }
    }
    for (e, (a, b)) in aristas.iter().enumerate() {
        let _ = writeln!(
            s,
            "edge $-1 -1 ${} ${} ${} ${} forward @7 unknown #",
            r_ve + a,
            r_ve + b,
            r_co + usos[&e][0],
            r_rc + e
        );
    }
    for i in 0..8 {
        let e = aristas.iter().position(|&(a, b)| a == i || b == i).unwrap();
        let _ = writeln!(s, "vertex $-1 -1 ${} ${} #", r_ar + e, r_pt + i);
    }
    for p in &v {
        let _ = writeln!(s, "point $-1 -1 {} {} {} #", p[0], p[1], p[2]);
    }
    for (c, n) in &caras {
        let o = v[c[0]];
        let u = [v[c[1]][0] - o[0], v[c[1]][1] - o[1], v[c[1]][2] - o[2]];
        let l = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        let _ = writeln!(
            s,
            "plane-surface $-1 -1 {} {} {} {} {} {} {} {} {} forward_v I I I I #",
            o[0],
            o[1],
            o[2],
            n[0],
            n[1],
            n[2],
            u[0] / l,
            u[1] / l,
            u[2] / l
        );
    }
    for (a, b) in &aristas {
        let (p, q) = (v[*a], v[*b]);
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let _ = writeln!(
            s,
            "straight-curve $-1 -1 {} {} {} {} {} {} I I #",
            p[0],
            p[1],
            p[2],
            d[0] / l,
            d[1] / l,
            d[2] / l
        );
    }
    s.push_str("End-of-ACIS-data\n");
    s
}

/// Un cilindro de radio `r` y alto `h` (dos tapas planas y la cara lateral
/// entre dos circulos), en SAT 4.0 (sin ids ni cadenas con @).
fn sat_cilindro(r: f64, h: f64) -> String {
    format!(
        "400 0 1 0\n7 pruebas 8 ACIS 4.0 24 Mon Jan 01 00:00:00 2026\n1 1e-06 1e-10\n\
body $-1 $1 $-1 $-1 #\n\
lump $-1 $-1 $2 $0 #\n\
shell $-1 $-1 $-1 $3 $-1 $1 #\n\
face $-1 $4 $6 $2 $-1 $9 forward single #\n\
face $-1 $5 $7 $2 $-1 $10 forward single #\n\
face $-1 $-1 $8 $2 $-1 $11 forward single #\n\
loop $-1 $-1 $12 $3 #\n\
loop $-1 $-1 $13 $4 #\n\
loop $-1 $16 $14 $5 #\n\
plane-surface $-1 0 0 0 0 0 -1 1 0 0 forward_v I I I I #\n\
plane-surface $-1 0 0 {h} 0 0 1 1 0 0 forward_v I I I I #\n\
cone-surface $-1 0 0 0 0 0 1 {r} 0 0 1 I I 0 1 {r} forward I I I I #\n\
coedge $-1 $12 $12 $14 $17 reversed $6 $-1 #\n\
coedge $-1 $13 $13 $15 $18 forward $7 $-1 #\n\
coedge $-1 $14 $14 $12 $17 forward $8 $-1 #\n\
coedge $-1 $15 $15 $13 $18 reversed $16 $-1 #\n\
loop $-1 $-1 $15 $5 #\n\
edge $-1 $19 $19 $12 $21 forward #\n\
edge $-1 $20 $20 $13 $22 forward #\n\
vertex $-1 $17 $23 #\n\
vertex $-1 $18 $24 #\n\
ellipse-curve $-1 0 0 0 0 0 1 {r} 0 0 1 I I #\n\
ellipse-curve $-1 0 0 {h} 0 0 1 {r} 0 0 1 I I #\n\
point $-1 {r} 0 0 #\n\
point $-1 {r} 0 {h} #\n\
End-of-ACIS-data\n"
    )
}

/// Una esfera entera (una cara sin lazos).
fn sat_esfera(r: f64) -> String {
    format!(
        "700 0 1 0\n@7 pruebas @8 ACIS 7.0 @24 Mon Jan 01 00:00:00 2026\n1 1e-06 1e-10\n\
body $-1 -1 $1 $-1 $-1 #\nlump $-1 -1 $-1 $2 $0 #\nshell $-1 -1 $-1 $-1 $3 $-1 $1 #\n\
face $-1 -1 $-1 $-1 $2 $-1 $4 forward single #\n\
sphere-surface $-1 -1 1 2 3 {r} 1 0 0 0 0 1 forward_v I I I I #\nEnd-of-ACIS-data\n"
    )
}

/// El mismo modelo en SAB: cada palabra con su etiqueta.
fn a_sab(sat: &str) -> Vec<u8> {
    let mut b = acis::CABECERA_SAB.to_vec();
    let mut lineas = sat.lines();
    let cab: Vec<i32> = lineas
        .next()
        .unwrap()
        .split_whitespace()
        .map(|x| x.parse().unwrap())
        .collect();
    b.extend_from_slice(&(cab[0].max(700)).to_le_bytes());
    for x in &cab[1..4] {
        b.extend_from_slice(&x.to_le_bytes());
    }
    for t in ["pruebas", "ACIS 7.0", "Mon Jan 01 00:00:00 2026"] {
        b.push(7);
        b.push(t.len() as u8);
        b.extend_from_slice(t.as_bytes());
    }
    lineas.next();
    for x in lineas.next().unwrap().split_whitespace() {
        b.push(6);
        b.extend_from_slice(&x.parse::<f64>().unwrap().to_le_bytes());
    }
    let ident = |b: &mut Vec<u8>, s: &str| {
        let partes: Vec<&str> = s.split('-').collect();
        for (i, p) in partes.iter().enumerate() {
            b.push(if i + 1 < partes.len() { 14 } else { 13 });
            b.push(p.len() as u8);
            b.extend_from_slice(p.as_bytes());
        }
    };
    let es400 = cab[0] < 700;
    for l in lineas {
        if l.starts_with("End-of") {
            break;
        }
        let mut w = l.split_whitespace().peekable();
        let tipo = w.next().unwrap();
        ident(&mut b, tipo);
        // Un SAT 4.0 no tiene id: el SAB 7.0 si.
        let mut primero = true;
        while let Some(x) = w.next() {
            match x {
                "#" => b.push(17),
                "forward" | "forward_v" | "single" | "I" => b.push(11),
                "reversed" | "reverse_v" | "double" | "F" => b.push(10),
                x if x.starts_with('$') => {
                    b.push(12);
                    b.extend_from_slice(&x[1..].parse::<i32>().unwrap().to_le_bytes());
                    if primero && es400 {
                        b.push(4);
                        b.extend_from_slice(&(-1i32).to_le_bytes());
                    }
                }
                x if x.starts_with('@') => {
                    let t = w.next().unwrap();
                    b.push(7);
                    b.push(t.len() as u8);
                    b.extend_from_slice(t.as_bytes());
                }
                x if x.contains('.') || x.contains('e') => {
                    b.push(6);
                    b.extend_from_slice(&x.parse::<f64>().unwrap().to_le_bytes());
                }
                x => match x.parse::<i32>() {
                    Ok(i) => {
                        b.push(4);
                        b.extend_from_slice(&i.to_le_bytes());
                    }
                    Err(_) => ident(&mut b, x),
                },
            }
            primero = false;
        }
    }
    for (t, s) in [(14u8, "End"), (14, "of"), (14, "ACIS"), (13, "data")] {
        b.push(t);
        b.push(s.len() as u8);
        b.extend_from_slice(s.as_bytes());
    }
    b
}

fn calidad() -> Calidad {
    Calidad {
        tolerancia: 0.0,
        angulo: 0.3,
        max_triangulos: 200_000,
    }
}

fn cerrado_y_volumen(d: &DatosAcis) -> (usize, f64, usize) {
    let (m, inf) = tres_d::teselar_acis(d, &calidad()).unwrap();
    assert_eq!(inf.fallidas, 0);
    let (v, _) = m.volumen_y_area();
    (m.aristas_abiertas(1e-9), v, m.triangulos())
}

fn sat(s: &str) -> DatosAcis {
    DatosAcis {
        binario: false,
        bytes: s.as_bytes().to_vec(),
    }
}

#[test]
fn caja_sat_y_sab_iguales_y_cerradas() {
    let s = sat_caja([10.0, 20.0, 30.0]);
    let (ab, v, t) = cerrado_y_volumen(&sat(&s));
    assert_eq!(ab, 0);
    assert!((v - 6000.0).abs() < 1e-6, "{v}");
    assert_eq!(t, 12);
    let b = DatosAcis {
        binario: true,
        bytes: a_sab(&s),
    };
    let (ab2, v2, t2) = cerrado_y_volumen(&b);
    assert_eq!((ab2, t2), (0, 12));
    assert!((v2 - v).abs() < 1e-9);
}

#[test]
fn caja_cifrada_como_en_el_dwg() {
    let s = sat_caja([1.0, 2.0, 3.0]);
    let cifrado = acis::descifrar_sat(s.as_bytes());
    assert_ne!(cifrado, s.as_bytes());
    // La sustitucion es su propia inversa.
    assert_eq!(acis::descifrar_sat(&cifrado), s.as_bytes());
}

#[test]
fn cilindro_y_esfera_cerrados_con_su_volumen() {
    let (ab, v, _) = cerrado_y_volumen(&sat(&sat_cilindro(5.0, 20.0)));
    assert_eq!(ab, 0);
    let exacto = std::f64::consts::PI * 25.0 * 20.0;
    assert!(v > exacto * 0.98 && v < exacto * 1.0001, "{v} {exacto}");
    let b = DatosAcis {
        binario: true,
        bytes: a_sab(&sat_cilindro(5.0, 20.0)),
    };
    let (ab2, v2, _) = cerrado_y_volumen(&b);
    assert_eq!(ab2, 0);
    assert!((v2 - v).abs() < 1e-9, "{v2} {v}");
    let (ab, v, _) = cerrado_y_volumen(&sat(&sat_esfera(7.0)));
    assert_eq!(ab, 0);
    let exacto = 4.0 / 3.0 * std::f64::consts::PI * 343.0;
    assert!(v > exacto * 0.98 && v < exacto * 1.0001, "{v} {exacto}");
}

#[test]
fn mas_detalle_mas_triangulos_y_mas_cerca() {
    let d = sat(&sat_esfera(1.0));
    let mut previo = 0;
    let mut err_previo = f64::INFINITY;
    for rel in [1e-1, 1e-2, 1e-3] {
        let c = Calidad {
            tolerancia: rel * 2.0,
            angulo: 1.0,
            max_triangulos: 1_000_000,
        };
        let (m, _) = tres_d::teselar_acis(&d, &c).unwrap();
        let (v, _) = m.volumen_y_area();
        let err = (4.0 / 3.0 * std::f64::consts::PI - v).abs();
        assert!(m.triangulos() > previo && err < err_previo);
        previo = m.triangulos();
        err_previo = err;
    }
}

/// Un DXF con lo 3D que no es ACIS: espesores, 3DFACE, MESH, un INSERT con
/// normal girada y un MINSERT.
const DXF3D: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1027\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\n0\n70\n0\n62\n7\n6\nContinuous\n\
0\nLAYER\n2\nROJA\n70\n0\n62\n1\n6\nContinuous\n0\nENDTAB\n0\nENDSEC\n\
0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n8\n0\n2\nPOSTE\n70\n0\n10\n0\n20\n0\n30\n0\n\
0\nCIRCLE\n8\n0\n62\n0\n10\n0\n20\n0\n30\n0\n40\n1\n39\n10\n0\nENDBLK\n8\n0\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nROJA\n10\n0\n20\n0\n30\n0\n11\n10\n21\n0\n31\n0\n39\n3\n\
0\nSOLID\n8\n0\n10\n0\n20\n0\n30\n0\n11\n1\n21\n0\n31\n0\n12\n0\n22\n1\n32\n0\n13\n1\n23\n1\n33\n0\n39\n2\n\
0\n3DFACE\n8\n0\n10\n0\n20\n0\n30\n5\n11\n1\n21\n0\n31\n5\n12\n1\n22\n1\n32\n5\n13\n0\n23\n1\n33\n5\n\
0\nMESH\n8\n0\n100\nAcDbEntity\n100\nAcDbSubDMesh\n71\n2\n72\n0\n91\n2\n92\n8\n\
10\n0\n20\n0\n30\n0\n10\n1\n20\n0\n30\n0\n10\n1\n20\n1\n30\n0\n10\n0\n20\n1\n30\n0\n\
10\n0\n20\n0\n30\n1\n10\n1\n20\n0\n30\n1\n10\n1\n20\n1\n30\n1\n10\n0\n20\n1\n30\n1\n\
93\n30\n90\n4\n90\n0\n90\n3\n90\n2\n90\n1\n90\n4\n90\n4\n90\n5\n90\n6\n90\n7\n90\n4\n90\n0\n90\n1\n90\n5\n90\n4\n\
90\n4\n90\n1\n90\n2\n90\n6\n90\n5\n90\n4\n90\n2\n90\n3\n90\n7\n90\n6\n90\n4\n90\n3\n90\n0\n90\n4\n90\n7\n94\n0\n95\n0\n90\n0\n\
0\nINSERT\n8\nROJA\n2\nPOSTE\n10\n100\n20\n0\n30\n0\n210\n1\n220\n0\n230\n0\n\
0\nINSERT\n8\n0\n2\nPOSTE\n10\n0\n20\n50\n30\n0\n41\n2\n42\n2\n43\n1\n70\n3\n71\n2\n44\n10\n45\n20\n\
0\nENDSEC\n0\nEOF\n";

#[test]
fn modelo_3d_de_un_dxf() {
    let d = leer(DXF3D.as_bytes(), &Opciones::default()).unwrap();
    let m = tres_d::modelo(&d, &Opciones3d::default());
    let tipos: Vec<&str> = m.informe.por_tipo.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(tipos, ["3DFACE", "CIRCLE", "LINE", "MESH", "SOLID"]);
    assert_eq!(m.metros_por_unidad, 0.001);
    assert_eq!(m.bloques.len(), 1);
    // 1 + 3 x 2 postes.
    assert_eq!(m.modelo.ejemplares.len(), 7);
    let planas = m.aplanar(usize::MAX);
    assert_eq!(planas.len(), 4 + 7);
    // El SOLID con espesor es un prisma cerrado de 1 x 1 x 2.
    let solido = planas.iter().find(|x| x.tipo == "SOLID").unwrap();
    assert_eq!(solido.malla.aristas_abiertas(1e-9), 0);
    assert!((solido.malla.volumen_y_area().0 - 2.0).abs() < 1e-9);
    // La LINE roja con espesor 3: una pared de 10 x 3.
    let linea = planas.iter().find(|x| x.tipo == "LINE").unwrap();
    assert_eq!(linea.color, [255, 0, 0, 255]);
    assert!((linea.malla.volumen_y_area().1 - 30.0).abs() < 1e-9);
    // MESH con dos niveles de suavizado: 6 x 16 cuadrilateros.
    let mesh = planas.iter().find(|x| x.tipo == "MESH").unwrap();
    assert_eq!(mesh.malla.triangulos(), 6 * 16 * 2);
    // El poste con normal (1,0,0): el tubo (espesor 10) va a lo largo de x,
    // con el color de su INSERT (el CIRCLE es PorBloque) y su capa.
    let roja = d.capas.iter().position(|c| c.nombre == "ROJA").unwrap() as u32;
    let poste = planas
        .iter()
        .find(|x| x.tipo == "CIRCLE" && x.capa == roja)
        .unwrap();
    let (a, b) = poste.malla.caja().unwrap();
    assert!(
        (a[0] - 0.0).abs() < 1e-9 && (b[0] - 10.0).abs() < 1e-9,
        "{a:?} {b:?}"
    );
    assert_eq!(poste.color, [255, 0, 0, 255]);
    // MINSERT 3 x 2 con escala 2 en la capa 0: la ultima celda en
    // (0 + 2·10, 50 + 1·20), con radio 2.
    let celdas: Vec<_> = planas
        .iter()
        .filter(|x| x.tipo == "CIRCLE" && x.capa == 0)
        .collect();
    assert_eq!(celdas.len(), 6);
    let mut hi = [f64::NEG_INFINITY; 3];
    for c in &celdas {
        let (_, b) = c.malla.caja().unwrap();
        for k in 0..3 {
            hi[k] = hi[k].max(b[k]);
        }
    }
    assert!(
        (hi[0] - 22.0).abs() < 0.01 && (hi[1] - 72.0).abs() < 0.01 && (hi[2] - 10.0).abs() < 1e-9,
        "{hi:?}"
    );
    let (lo, _) = m.caja.unwrap();
    assert!(lo[2] >= -1.0 - 1e-9, "{lo:?}");
    // El bufer.
    let b = tres_d::empaquetar(&m);
    let (capas, mallas, bloques, tris) = tres_d::resumen_paquete(&b).unwrap();
    assert_eq!((capas, mallas, bloques), (d.capas.len(), m.mallas.len(), 2));
    assert_eq!(tris, m.triangulos());
}

#[test]
fn niveles_de_detalle_del_modelo() {
    let d = leer(DXF3D.as_bytes(), &Opciones::default()).unwrap();
    let bajo = tres_d::modelo(&d, &Opciones3d::nivel(0)).triangulos();
    let alto = tres_d::modelo(&d, &Opciones3d::nivel(3)).triangulos();
    assert!(bajo < alto, "{bajo} {alto}");
}

// ------------------------------------------------------------ robustez

struct Azar(u64);
impl Azar {
    fn sig(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn hasta(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.sig() % n as u64) as usize
        }
    }
}

fn mutar(base: &[u8], az: &mut Azar, texto: bool) -> Vec<u8> {
    let mut v = base.to_vec();
    for _ in 0..1 + az.hasta(6) {
        if v.is_empty() {
            break;
        }
        let i = az.hasta(v.len());
        match az.hasta(6) {
            0 => v[i] = az.sig() as u8,
            1 => v[i] ^= 1 << az.hasta(8),
            2 => v.truncate(i),
            3 => {
                let n = az.hasta(48).min(v.len() - i);
                let t = v[i..i + n].to_vec();
                let j = az.hasta(v.len());
                v.splice(j..j, t);
            }
            4 => {
                let n = az.hasta(24).min(v.len() - i);
                v.drain(i..i + n);
            }
            _ if texto => {
                // Numeros extremos o punteros a cualquier sitio.
                let t = [
                    "1e308", "-1e308", "nan", "$999999", "$-7", "{", "}", "#", "0", "-0", "@99999",
                ];
                let x = t[az.hasta(t.len())].as_bytes();
                v.splice(i..i, x.iter().copied());
            }
            _ => {
                for k in 0..4.min(v.len() - i) {
                    v[i + k] = [0u8, 0xff, 0x7f, 0x80][az.hasta(4)];
                }
            }
        }
    }
    v
}

fn veces() -> usize {
    std::env::var("LECTOR_CAD_FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1500)
}

fn sin_panico(d: &DatosAcis) {
    let t = std::time::Instant::now();
    let r = catch_unwind(AssertUnwindSafe(|| {
        let _ = tres_d::teselar_acis(d, &calidad());
    }));
    assert!(r.is_ok(), "panico con {} bytes", d.bytes.len());
    if t.elapsed().as_secs() >= 5 {
        if let Ok(p) = std::env::var("LECTOR_CAD_LENTO") {
            let _ = std::fs::write(p, &d.bytes);
        }
        panic!("demasiado lento: {:?}", t.elapsed());
    }
}

#[test]
fn sat_mutado_no_revienta() {
    let mut az = Azar(0xACE5_0001);
    for base in [
        sat_caja([1.0, 2.0, 3.0]),
        sat_cilindro(2.0, 5.0),
        sat_esfera(3.0),
    ] {
        for _ in 0..veces() {
            let v = mutar(base.as_bytes(), &mut az, true);
            sin_panico(&DatosAcis {
                binario: false,
                bytes: v,
            });
        }
    }
}

#[test]
fn sab_mutado_no_revienta() {
    let mut az = Azar(0xACE5_0002);
    for base in [
        sat_caja([1.0, 2.0, 3.0]),
        sat_cilindro(2.0, 5.0),
        sat_esfera(3.0),
    ] {
        let b = a_sab(&base);
        for _ in 0..veces() {
            let v = mutar(&b, &mut az, false);
            sin_panico(&DatosAcis {
                binario: true,
                bytes: v,
            });
        }
    }
}

#[test]
fn subtipos_anidados_sin_fin_se_cortan() {
    // 100 000 llaves abiertas: el limite de profundidad lo para.
    let mut s =
        String::from("700 0 1 0\n@1 a @1 b @1 c\n1 1e-6 1e-10\nspline-surface $-1 -1 forward ");
    s.push_str(&"{ ".repeat(100_000));
    let r = acis::leer(&sat(&s), &acis::LimitesAcis::default());
    assert!(r.is_err());
    // Y un ref que apunta a si mismo no da vueltas para siempre.
    let s = "700 0 1 0\n@1 a @1 b @1 c\n1 1e-6 1e-10\nbody $-1 -1 $1 $-1 $-1 #\nlump $-1 -1 $1 $2 $0 #\n\
shell $-1 -1 $2 $-1 $3 $-1 $1 #\nface $-1 -1 $3 $4 $2 $-1 $5 forward single #\nloop $-1 -1 $4 $6 $3 #\n\
spline-surface $-1 -1 forward { ref 0 } I I I I #\ncoedge $-1 -1 $6 $6 $6 $7 forward $4 $-1 #\n\
edge $-1 -1 $8 $8 $6 $-1 forward #\nvertex $-1 -1 $7 $9 #\npoint $-1 -1 0 0 0 #\nEnd-of-ACIS-data\n";
    sin_panico(&sat(s));
}

#[test]
fn dxf_3d_mutado_no_revienta() {
    let mut az = Azar(0xACE5_0003);
    for _ in 0..veces() {
        let v = mutar(DXF3D.as_bytes(), &mut az, true);
        let r = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(d) = leer(&v, &Opciones::default()) {
                let o = Opciones3d {
                    max_triangulos: 200_000,
                    ..Opciones3d::default()
                };
                let m = tres_d::modelo(&d, &o);
                let _ = tres_d::empaquetar(&m);
            }
        }));
        assert!(r.is_ok());
    }
}

// ------------------------------------------------- lo unificado (nov-2026)

/// Una cara plana suelta de cuatro aristas rectas (SAT 4.0) por los puntos
/// dados, en ese orden.
fn sat_cara(p: [[f64; 2]; 4]) -> String {
    let mut s = String::from(
        "400 0 1 0\n7 prueba 8 ACIS 4.0 24 Mon Jan 01 00:00:00 2026\n1 1e-06 1e-10\n\
body $-1 $1 $-1 $-1 #\nlump $-1 $-1 $2 $0 #\nshell $-1 $-1 $-1 $3 $-1 $1 #\n\
face $-1 $-1 $4 $2 $-1 $5 forward double out #\nloop $-1 $-1 $6 $3 #\n\
plane-surface $-1 0 0 0 0 0 1 1 0 0 forward_v I I I I #\n\
coedge $-1 $7 $9 $-1 $10 forward $4 $-1 #\ncoedge $-1 $8 $6 $-1 $11 forward $4 $-1 #\n\
coedge $-1 $9 $7 $-1 $12 forward $4 $-1 #\ncoedge $-1 $6 $8 $-1 $13 forward $4 $-1 #\n\
edge $-1 $14 $15 $6 $18 forward #\nedge $-1 $15 $16 $7 $19 forward #\n\
edge $-1 $16 $17 $8 $20 forward #\nedge $-1 $17 $14 $9 $21 forward #\n\
vertex $-1 $10 $22 #\nvertex $-1 $11 $23 #\nvertex $-1 $12 $24 #\nvertex $-1 $13 $25 #\n",
    );
    for k in 0..4 {
        let (a, b) = (p[k], p[(k + 1) % 4]);
        let _ = writeln!(
            s,
            "straight-curve $-1 {} {} 0 {} {} 0 I I #",
            a[0],
            a[1],
            b[0] - a[0],
            b[1] - a[1]
        );
    }
    for q in p {
        let _ = writeln!(s, "point $-1 {} {} 0 #", q[0], q[1]);
    }
    s.push_str("End-of-ACIS-data\n");
    s
}

#[test]
fn lazo_que_se_corta_a_si_mismo() {
    // Un cuadrado normal: area 4.
    let (m, inf) = tres_d::teselar_acis(
        &sat(&sat_cara([[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]])),
        &calidad(),
    )
    .unwrap();
    assert_eq!((inf.exactas, inf.fallidas), (1, 0));
    assert!((m.volumen_y_area().1 - 4.0).abs() < 1e-9);
    // En pajarita (se cruza en (1, 1)): los dos triangulos, area 2.
    let (m, inf) = tres_d::teselar_acis(
        &sat(&sat_cara([[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]])),
        &calidad(),
    )
    .unwrap();
    assert_eq!(inf.fallidas, 0);
    assert!(
        (m.volumen_y_area().1 - 2.0).abs() < 1e-9,
        "{}",
        m.volumen_y_area().1
    );
    assert!(m
        .posiciones
        .iter()
        .any(|p| (p[0] - 1.0).abs() < 1e-9 && (p[1] - 1.0).abs() < 1e-9));
}

#[test]
fn sab_de_asm_y_sat_de_antes_de_acis_2() {
    // El SAB de AutoCAD 2018+ empieza por «ASM BinaryFile4»: lo mismo.
    let caja = sat_caja([2.0, 3.0, 4.0]);
    let mut asm = a_sab(&caja);
    assert!(asm.starts_with(acis::CABECERA_SAB));
    asm.splice(
        ..acis::CABECERA_SAB.len(),
        acis::CABECERA_SAB_ASM.iter().copied(),
    );
    assert!(acis::es_sab(&asm));
    let (ab, v, _) = cerrado_y_volumen(&DatosAcis {
        binario: true,
        bytes: asm,
    });
    assert_eq!(ab, 0);
    assert!((v - 24.0).abs() < 1e-9);
    // ACIS 1.x (los 3DSOLID de R13 y R14): la cabecera es una sola linea.
    let viejo =
        b"106 3 1 0\nbody $-1 $1 $-1 $-1 #\nlump $-1 $-1 $2 $0 #\nshell $-1 $-1 $-1 $-1 $1 #\n";
    let (cab, regs) = acis::registros(viejo, false, &acis::LimitesAcis::default()).unwrap();
    assert_eq!(cab.version, 106);
    assert_eq!(regs.len(), 3);
    assert_eq!(regs[0].tipo, "body");
    // Las etiquetas 18 (cadena larga) y 23 (entero de 8 bytes) del SAB.
    let mut b = acis::CABECERA_SAB.to_vec();
    for x in [700i32, 0, 1, 0] {
        b.extend_from_slice(&x.to_le_bytes());
    }
    for t in ["a", "b", "c"] {
        b.extend_from_slice(&[7, 1]);
        b.extend_from_slice(t.as_bytes());
    }
    for x in [1.0f64, 1e-6, 1e-10] {
        b.push(6);
        b.extend_from_slice(&x.to_le_bytes());
    }
    b.extend_from_slice(&[13, 4]);
    b.extend_from_slice(b"cosa");
    b.push(23);
    b.extend_from_slice(&3i64.to_le_bytes());
    b.push(18);
    b.extend_from_slice(&2u32.to_le_bytes());
    b.extend_from_slice(b"xy");
    b.push(17);
    let (_, regs) = acis::registros(&b, true, &acis::LimitesAcis::default()).unwrap();
    assert_eq!(
        regs[0].valores,
        [acis::Valor::Ent(3), acis::Valor::Texto("xy".into())]
    );
}

#[test]
fn la_malla_de_una_entidad_sin_desplegar_bloques() {
    let d = leer(DXF3D.as_bytes(), &Opciones::default()).unwrap();
    let o = Opciones3d::default();
    let m = tres_d::modelo(&d, &o);
    let mut con_malla = 0;
    for b in &d.bloques {
        for e in &b.entidades {
            let r = tres_d::malla_de_entidad(e, &o).unwrap();
            assert_eq!(r.is_some(), tres_d::es_3d(e), "{}", e.tipo());
            if matches!(e.forma, lector_cad::Forma::Insercion(_)) {
                assert!(r.is_none());
            }
            let Some(x) = r else { continue };
            con_malla += 1;
            // La misma que la del modelo (que solo la coloca).
            assert!(m.mallas.contains(&x.malla), "{}", e.tipo());
        }
    }
    assert_eq!(con_malla, m.mallas.len());
    // El CIRCLE del bloque: un cilindro con tapas, en las coordenadas del
    // bloque (no en las de sus siete INSERT).
    let circulo = d
        .bloques
        .iter()
        .flat_map(|b| &b.entidades)
        .find(|e| e.tipo() == "CIRCLE")
        .unwrap();
    let x = tres_d::malla_de_entidad(circulo, &o).unwrap().unwrap();
    assert_eq!(x.malla.aristas_abiertas(1e-9), 0);
    assert!(x.malla.volumen_y_area().0 > 0.0);
}

#[test]
fn solidos_en_hilos_dan_lo_mismo_y_se_ven_en_planta() {
    // Varios 3DSOLID (cajas en SAT sin cifrar) en un DXF.
    let mut dxf = String::from(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n",
    );
    for k in 0..6 {
        dxf.push_str("0\n3DSOLID\n5\n");
        let _ = writeln!(dxf, "{:X}", 0x100 + k);
        dxf.push_str("8\n0\n100\nAcDbEntity\n100\nAcDbModelerGeometry\n70\n1\n");
        for l in sat_caja([1.0 + k as f64, 2.0, 3.0]).lines() {
            let _ = write!(dxf, "1\n{l}\n");
        }
    }
    dxf.push_str("0\nENDSEC\n0\nEOF\n");
    let con_cajas = Opciones {
        cajas: true,
        ..Default::default()
    };
    let d = leer(dxf.as_bytes(), &con_cajas).unwrap();
    let mut o = Opciones3d {
        hilos: 1,
        ..Default::default()
    };
    let uno = tres_d::modelo(&d, &o);
    o.hilos = 4;
    let varios = tres_d::modelo(&d, &o);
    assert_eq!(uno, varios);
    assert_eq!(uno.mallas.len(), 6);
    assert_eq!(uno.informe.caras_exactas, 36);
    // En planta: cada caja en alambre (sus 12 aristas), con su caja.
    let e = &d.modelo()[0];
    assert_eq!(tres_d::aristas_de_entidad(e, 0.0).len(), 12);
    assert_eq!(
        tres_d::caja_de_entidad(e),
        Some(([0.0; 3], [1.0, 2.0, 3.0]))
    );
    assert!(d.bloques[d.indice_modelo().unwrap()].caja(0).is_some());
    let t = lector_cad::teselar::teselar(&d, &Default::default());
    assert!(!t.trazos.is_empty() && t.sin_dibujar.is_empty());
    let sin = lector_cad::teselar::OpcionesTeselado {
        alambre_3d: false,
        ..Default::default()
    };
    let t = lector_cad::teselar::teselar(&d, &sin);
    assert!(t.trazos.is_empty() && t.sin_dibujar.len() == 6);
    // Y a DXF R12, como 3DFACE.
    let r12 = lector_cad::escribir::a_dxf_r12(&d);
    assert!(r12.contains("3DFACE"));
}

#[test]
fn derivadas_exactas_de_una_superficie_racional() {
    // Una NURBS de grado 2 x 1 con pesos: las derivadas de las funciones
    // base contra las diferencias.
    let s = acis::SuperficieBs {
        u: acis::BSpline {
            grado: 2,
            nudos: vec![0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0],
        },
        v: acis::BSpline {
            grado: 1,
            nudos: vec![0.0, 0.0, 3.0, 3.0],
        },
        nu: 4,
        nv: 2,
        polos: vec![
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.5],
            [3.0, 2.0, -0.5],
            [4.0, 0.0, 0.0],
            [0.0, 0.5, 5.0],
            [1.0, 3.0, 5.5],
            [3.0, 2.5, 4.5],
            [4.0, 0.0, 6.0],
        ],
        pesos: vec![1.0, 0.7, 1.3, 1.0, 1.0, 2.0, 0.5, 1.0],
        invertida: false,
        cerrada: [false, false],
    };
    let h = 1e-6;
    for (u, v) in [(0.3, 0.4), (1.0, 1.5), (1.7, 2.9), (0.0, 0.0), (2.0, 3.0)] {
        let (p, du, dv) = s.punto_y_derivadas(u, v).unwrap();
        assert_eq!(Some(p), s.punto(u, v));
        // Diferencias hacia dentro del dominio (en los bordes, de un lado).
        let (u0, u1) = ((u - h).max(0.0), (u + h).min(2.0));
        let (v0, v1) = ((v - h).max(0.0), (v + h).min(3.0));
        let (a, b) = (s.punto(u0, v).unwrap(), s.punto(u1, v).unwrap());
        let (c, e) = (s.punto(u, v0).unwrap(), s.punto(u, v1).unwrap());
        for k in 0..3 {
            assert!(
                (du[k] - (b[k] - a[k]) / (u1 - u0)).abs() < 1e-4,
                "du {u} {v}"
            );
            assert!(
                (dv[k] - (e[k] - c[k]) / (v1 - v0)).abs() < 1e-4,
                "dv {u} {v}"
            );
        }
    }
}

/// Los planos de `LECTOR_CAD_MUESTRAS` en 3D, enteros y mutados: los ACIS
/// de verdad (SAT de todas las versiones, SAB, AcDs) mutados dentro de su
/// entidad, que es donde un fichero roto llega mas lejos.
///
/// ```sh
/// LECTOR_CAD_MUESTRAS=/ruta/planos cargo test --release -p lector-cad --test tres_d -- --ignored --nocapture
/// ```
#[test]
#[ignore = "lee y muta los planos de LECTOR_CAD_MUESTRAS (LECTOR_CAD_MUTACIONES por modelo ACIS)"]
fn carpeta_3d_entera_y_mutada() {
    let Ok(dir) = std::env::var("LECTOR_CAD_MUESTRAS") else {
        return;
    };
    let veces: usize = std::env::var("LECTOR_CAD_MUTACIONES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    let mut rutas: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    rutas.sort();
    let mut az = Azar(0xACE5_0007);
    let (mut planos, mut solidos, mut mutados) = (0, 0, 0);
    for ruta in rutas {
        let Ok(datos) = std::fs::read(&ruta) else {
            continue;
        };
        let Ok(mut d) = leer(&datos, &Opciones::default()) else {
            continue;
        };
        planos += 1;
        let o = Opciones3d {
            max_triangulos: 300_000,
            ..Opciones3d::nivel(1)
        };
        let nombre = ruta.display().to_string();
        let r = catch_unwind(AssertUnwindSafe(|| {
            let m = tres_d::modelo(&d, &o);
            let _ = tres_d::empaquetar(&m);
            let _ = lector_cad::teselar::teselar(&d, &Default::default());
        }));
        assert!(r.is_ok(), "{nombre}");
        // Cada modelo ACIS, mutado en su sitio.
        for b in 0..d.bloques.len() {
            for i in 0..d.bloques[b].entidades.len() {
                let Some(lector_cad::Geom3d::Acis(a)) = d.bloques[b].entidades[i].tres_d.as_deref()
                else {
                    continue;
                };
                let bueno = a.clone();
                solidos += 1;
                for _ in 0..veces {
                    let roto = DatosAcis {
                        binario: bueno.binario,
                        bytes: mutar(&bueno.bytes, &mut az, !bueno.binario),
                    };
                    d.bloques[b].entidades[i].tres_d =
                        Some(Box::new(lector_cad::Geom3d::Acis(roto)));
                    let e = &d.bloques[b].entidades[i];
                    let r = catch_unwind(AssertUnwindSafe(|| {
                        let _ = tres_d::malla_de_entidad(e, &o);
                        let _ = tres_d::aristas_de_entidad(e, 0.0);
                        let _ = tres_d::caja_de_entidad(e);
                    }));
                    assert!(r.is_ok(), "{nombre} {:X}", e.handle);
                    mutados += 1;
                }
                d.bloques[b].entidades[i].tres_d = Some(Box::new(lector_cad::Geom3d::Acis(bueno)));
            }
        }
    }
    println!("{planos} planos, {solidos} modelos ACIS, {mutados} mutados sin caerse");
}
