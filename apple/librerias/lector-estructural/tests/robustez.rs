//! Archivos rotos, cortados o malintencionados: siempre un modelo o un `Error`, nunca un pánico ni un cuelgue.

mod comun;

use lector_estructural::geometria::{Opciones, escena};
use lector_estructural::*;

/// Un generador de números al azar, sencillo y repetible.
struct Azar(u64);
impl Azar {
    fn sig(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Lee y, si sale un modelo, hace su escena y la ficha de cada pieza (que tampoco deben caerse).
fn probar(b: &[u8], nombre: &str) {
    let t0 = std::time::Instant::now();
    let r = leer_bytes(b, nombre);
    // Un pánico dentro del lector sale como este error: no debe pasar nunca.
    if let Err(Error::Io(e)) = &r {
        assert!(
            !e.contains("se cayó"),
            "{nombre}: el lector entró en pánico"
        );
    }
    assert!(t0.elapsed().as_secs() < 20, "{nombre}: {:?}", t0.elapsed());
    if let Ok(m) = r {
        let e = escena(&m, &Opciones::default());
        for p in &e.piezas {
            assert!(
                p.puntos.iter().all(|q| q.iter().all(|x| x.is_finite())),
                "{nombre}: puntos no finitos"
            );
            assert!(p.indices.iter().all(|&i| (i as usize) < p.puntos.len()));
            let _ = ficha::de_pieza(&m, p);
        }
        let _ = ficha::resumen(&m);
    }
}

const TODOS: [(&str, &str); 6] = [
    (comun::S2K, "a.s2k"),
    (comun::E2K, "a.e2k"),
    (comun::F2K, "a.f2k"),
    (comun::STD, "a.std"),
    (comun::TCL, "a.tcl"),
    (comun::STR, "a.str"),
];

#[test]
fn cortados_en_cualquier_sitio() {
    for (t, n) in TODOS {
        let b = t.as_bytes();
        for k in (0..b.len()).step_by(7) {
            probar(&b[..k], n);
        }
    }
}

#[test]
fn con_bytes_cambiados() {
    let mut az = Azar(0x9E37_79B9_7F4A_7C15);
    for (t, n) in TODOS {
        let veces = if n.ends_with(".tcl") { 60 } else { 300 };
        for _ in 0..veces {
            let mut b = t.as_bytes().to_vec();
            for _ in 0..1 + az.sig() % 8 {
                let k = (az.sig() % b.len() as u64) as usize;
                b[k] = match az.sig() % 6 {
                    0 => b'"',
                    1 => b'\n',
                    2 => b'{',
                    3 => b'[',
                    4 => b'9',
                    _ => (az.sig() & 0xff) as u8,
                };
            }
            probar(&b, n);
        }
    }
}

#[test]
fn basura_y_casos_raros() {
    let mut az = Azar(12345);
    for n in [
        "a.s2k", "a.e2k", "a.std", "a.tcl", "a.str", "a.sdb", "a.edb", "a.txt", "a",
    ] {
        for largo in [0usize, 1, 47, 48, 52, 100, 5000] {
            let b: Vec<u8> = (0..largo).map(|_| (az.sig() & 0xff) as u8).collect();
            probar(&b, n);
        }
    }
    // Números enormes, NaN y coordenadas imposibles.
    let t = "TABLE:  \"JOINT COORDINATES\"\n   Joint=1   XorR=1e308   Y=1e308   Z=NaN\n   Joint=2   XorR=0   Y=0   Z=0\n   Joint=3   XorR=1e300   Y=0   Z=0\nTABLE:  \"CONNECTIVITY - FRAME\"\n   Frame=1   JointI=2   JointJ=3\n   Frame=2   JointI=2   JointJ=2\nTABLE:  \"FRAME SECTION ASSIGNMENTS\"\n   Frame=1   AnalSect=X\nTABLE:  \"FRAME SECTION PROPERTIES 01 - GENERAL\"\n   SectionName=X   Shape=Rectangular   t3=1e300   t2=-5\n";
    probar(t.as_bytes(), "raro.s2k");
    // Un e2k con un área de 999999 puntos, un piso con altura negativa y una línea que se repite muchos pisos.
    let t = "$ STORIES - IN SEQUENCE FROM TOP\n  STORY \"S1\" HEIGHT -3\n  STORY \"Base\" ELEV 0\n$ POINT COORDINATES\n  POINT \"1\" 0 0\n  POINT \"2\" 1 0\n$ AREA CONNECTIVITIES\n  AREA \"F\" FLOOR 999999 \"1\" \"2\"\n$ LINE CONNECTIVITIES\n  LINE \"C\" COLUMN \"1\" \"1\" 99999999999\n$ LINE ASSIGNS\n  LINEASSIGN \"C\" \"S1\" SECTION \"Z\"\n";
    probar(t.as_bytes(), "raro.e2k");
    // STAAD con listas gigantes y generación sin fin.
    let t = "STAAD SPACE\nJOINT COORDINATES\n1 0 0 0 999999999 1 1 1 1\nMEMBER INCIDENCES\n1 1 2 999999999 1 1\nSUPPORTS\n1 TO 99999999999 FIXED\nFINISH\n";
    probar(t.as_bytes(), "raro.std");
    // OpenSees que se llama a sí mismo, con un bucle sin fin y con corchetes sin cerrar.
    for t in [
        "proc f {x} { f $x }\nf 1\nnode 1 0 0 0\n",
        "model basic -ndm 3\nnode 1 0 0 0\nnode 2 1 0 0\nelement truss 1 1 2 1 1\nwhile {1} {}\n",
        "model basic -ndm 3\nnode 1 [expr 1+\n",
        "model basic\nnode 1 0 0 0\nnode 2 0 0 1\nset a [[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[\nelement truss 1 1 2 1 1\n",
    ] {
        probar(t.as_bytes(), "raro.tcl");
    }
    let hondo = format!(
        "model basic -ndm 3\nnode 1 0 0 0\nnode 2 0 0 [expr {}1{}]\nelement truss 1 1 2 1 1\nfix 1 1 1 1\n",
        "(".repeat(5000),
        ")".repeat(5000)
    );
    probar(hondo.as_bytes(), "hondo.tcl");
    // Robot con listas sin fin.
    let t = "ROBOT97\nNODes\n 1 0 0 0\n 2 1 0 0\nELEments\n 1 1 2\nSUPports\n 1to99999999999By1 UX\nEND\n";
    probar(t.as_bytes(), "raro.str");
}

#[test]
fn binarios_de_csi_cortados_y_cambiados() {
    let mut az = Azar(777);
    for b in [
        csi_binario::sintetico::sap2000(2, 2, 2, 6),
        csi_binario::sintetico::etabs(3, 2),
        csi_binario::sintetico::etabs_completo(2, 2),
    ] {
        for k in 0..60 {
            let corte = (b.len() * k / 60).max(1);
            probar(&b[..corte], "a.sdb");
            probar(&b[..corte], "a.edb");
        }
        for _ in 0..200 {
            let mut c = b.clone();
            for _ in 0..8 {
                let i = (az.sig() as usize) % c.len();
                c[i] = az.sig() as u8;
            }
            probar(&c, "a.edb");
        }
    }
    // Muchos ceros y uno cortado por la mitad: ni cae ni se cuelga.
    let ceros = vec![0u8; 3_000_000];
    let mut b = csi_binario::sintetico::archivo("SAP2000", "24.0.0", &ceros, false);
    probar(&b, "ceros.sdb");
    b.truncate(b.len() / 2);
    probar(&b, "ceros.sdb");
}
