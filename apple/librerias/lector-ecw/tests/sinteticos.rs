//! Archivos sintéticos generados aquí (con el codificador de `comun`): todos los tipos de subbanda, tabla de bloques
//! comprimida, gris, YUV y multibanda, bloques de varios tamaños; la imagen entera se compara con la reconstrucción
//! por las fórmulas explícitas de la especificación, y cualquier ventana con el recorte de la imagen entera.

mod comun;
use comun::{Azar, Cod, Sintetico, TODOS};
use lector_ecw::{Ecw, Error, FormatoColor, Opciones};
use std::io::Cursor;

fn comprobar(s: &Sintetico, bytes: Vec<u8>, a: &mut Azar) {
    let mut e = Ecw::desde(Cursor::new(bytes)).unwrap();
    let n = s.niveles.len();
    let op = Opciones::default();
    for r in 0..=n {
        let (w, h) = e.info().tam_resolucion(r);
        let refe = s.referencia(r);
        let leidas = e.leer_bandas(r, 0, 0, w, h).unwrap();
        let vista = if s.color == 1 {
            1
        } else if s.bandas >= 3 {
            3
        } else {
            1
        };
        assert_eq!(leidas.len(), vista);
        for (b, (l, rf)) in leidas.iter().zip(&refe).enumerate() {
            for (i, (x, y)) in l.iter().zip(rf).enumerate() {
                assert!(
                    (x - y).abs() <= 1e-3 * (1.0 + y.abs()),
                    "r={r} banda {b} px {i}: {x} frente a {y}"
                );
            }
        }
        let todo = e.leer_rgba(r, 0, 0, w, h, &op).unwrap();
        for _ in 0..12 {
            let x0 = a.hasta(w as u64) as u32;
            let y0 = a.hasta(h as u64) as u32;
            let vw = 1 + a.hasta((w - x0) as u64) as u32;
            let vh = 1 + a.hasta((h - y0) as u64) as u32;
            let v = e.leer_rgba(r, x0, y0, vw, vh, &op).unwrap();
            for y in 0..vh {
                let d = ((y * vw) * 4) as usize;
                let o = (((y0 + y) * w + x0) * 4) as usize;
                assert_eq!(
                    &v[d..d + vw as usize * 4],
                    &todo[o..o + vw as usize * 4],
                    "r={r} ventana {x0},{y0} {vw}×{vh}"
                );
            }
        }
    }
}

/// Ancho, alto, niveles, bandas, color y bloque de un sintetico.
type Forma = (u32, u32, usize, u16, u8, (u16, u16));

#[test]
fn todos_los_tipos_y_formas() {
    let mut a = Azar(0x1234_5678_9abc_def1);
    let formas: &[Forma] = &[
        (10, 7, 2, 1, 1, (4, 4)),
        (37, 23, 3, 3, 2, (8, 8)),
        (64, 64, 3, 3, 2, (16, 16)),
        (65, 33, 4, 1, 1, (8, 4)),
        (50, 41, 2, 4, 3, (6, 10)),
        (300, 170, 4, 3, 2, (64, 64)),
        (1100, 20, 3, 3, 2, (64, 8)),
        (9, 1030, 2, 1, 1, (16, 64)),
        (3, 3, 1, 3, 2, (2, 2)),
    ];
    for (f, &(w, h, n, nb, color, bloque)) in formas.iter().enumerate() {
        let s = Sintetico::azar(&mut a, w, h, n, nb, color, bloque);
        // Cada subbanda con un tipo distinto, en rueda (desplazada por forma).
        let bytes = s.escribir(|i| TODOS[(i + f) % TODOS.len()]);
        comprobar(&s, bytes, &mut a);
        // Y todo con un mismo tipo.
        for c in TODOS {
            let bytes = s.escribir(|_| c);
            comprobar(&s, bytes, &mut a);
        }
    }
}

#[test]
fn tabla_de_bloques_comprimida() {
    let mut a = Azar(77);
    for c in [Cod::Rango, Cod::Huffman, Cod::Racha] {
        let mut s = Sintetico::azar(&mut a, 70, 45, 3, 3, 2, (8, 8));
        s.tabla = Some(c);
        let bytes = s.escribir(|i| TODOS[i % 6]);
        comprobar(&s, bytes, &mut a);
    }
}

#[test]
fn escala_distinta_de_uno() {
    let mut a = Azar(99);
    let mut s = Sintetico::azar(&mut a, 40, 30, 2, 1, 1, (8, 8));
    s.escala = 3;
    let bytes = s.escribir(|i| TODOS[i % 6]);
    comprobar(&s, bytes, &mut a);
}

#[test]
fn solo_lee_los_bloques_que_hacen_falta() {
    let mut a = Azar(5);
    let s = Sintetico::azar(&mut a, 512, 512, 3, 3, 2, (32, 32));
    let bytes = s.escribir(|_| Cod::Huffman);
    let mut e = Ecw::desde(Cursor::new(bytes)).unwrap();
    let total = e.info().bloques;
    e.leer_rgba(3, 100, 100, 20, 20, &Opciones::default())
        .unwrap();
    // Nivel 2 (256²): 1 bloque (o 2 por el margen); nivel 1: 1; nivel 0: 1.
    assert!(
        e.bloques_leidos <= 6,
        "leyó {} de {total}",
        e.bloques_leidos
    );
    let antes = e.bloques_leidos;
    e.leer_rgba(3, 100, 100, 20, 20, &Opciones::default())
        .unwrap();
    assert_eq!(e.bloques_leidos, antes, "la segunda vez, de la caché");
}

#[test]
fn fondo_blanco_transparente() {
    // Un gris con el LL a 255 (y sin detalles) en una esquina: fondo blanco.
    let mut a = Azar(3);
    let mut s = Sintetico::azar(&mut a, 40, 40, 2, 1, 1, (8, 8));
    let (w0, h0) = s.niveles[0];
    // Paso 1 en el LL para que 255 sea exacto; detalles a cero.
    s.pasos[0][0] = 1;
    for y in 0..h0 {
        for x in 0..w0 {
            if x + y < 6 || x + y > w0 + h0 - 6 {
                s.coef[0][0][0][(y * w0 + x) as usize] = 255;
            }
        }
    }
    for k in 0..s.niveles.len() {
        let desde = if k == 0 { 1 } else { 0 };
        for sb in &mut s.coef[k][0][desde..] {
            sb.iter_mut().for_each(|v| *v = 0);
        }
    }
    let mut e = Ecw::desde(Cursor::new(s.escribir(|_| Cod::Huffman))).unwrap();
    assert_eq!(e.fondo_probable().unwrap(), Some([255, 255, 255]));
    let op = Opciones {
        fondo_transparente: Some([255, 255, 255]),
    };
    let px = e.leer_rgba(2, 0, 0, 40, 40, &op).unwrap();
    assert_eq!(px[3], 0, "la esquina, transparente");
    assert!(px.chunks_exact(4).any(|p| p[3] == 255));
    assert!(px.chunks_exact(4).all(|p| p[3] == 255 || p == [0, 0, 0, 0]));
}

#[test]
fn version_1_y_3() {
    let mut a = Azar(11);
    let s = Sintetico::azar(&mut a, 20, 20, 2, 1, 1, (8, 8));
    let mut b = s.escribir(|_| Cod::Raw);
    // v3: aviso claro, sin intentar nada más.
    let mut v3 = b.clone();
    v3[1] = 3;
    assert!(matches!(
        Ecw::desde(Cursor::new(v3)),
        Err(Error::VersionNoSoportada(3))
    ));
    // v1: sin los 67 bytes de georreferencia.
    b[1] = 1;
    b.drain(22..89);
    let e = Ecw::desde(Cursor::new(b)).unwrap();
    assert_eq!(e.info().version, 1);
    assert_eq!(e.info().color, FormatoColor::Gris);
    assert!(!e.info().georreferencia.es_util());
}
