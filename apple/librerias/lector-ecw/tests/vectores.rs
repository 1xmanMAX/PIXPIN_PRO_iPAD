//! Los vectores de prueba sintéticos de la especificación (§14): subbandas sueltas, síntesis 1D y el archivo de
//! 332 bytes con sus valores intermedios y sus salidas.

mod comun;
use comun::hex;
use lector_ecw::{decodificar_subbanda, Ecw, FormatoColor, Opciones, Unidades};
use std::io::Cursor;

#[test]
fn subbandas_sueltas() {
    let casos: &[(&str, &str, &[i16])] = &[
        (
            "huffman_1",
            "02 0500 00 40 00 63 80 2c01 39",
            &[0, 0, 0, 0, 300, 0, 0, 0],
        ),
        ("huffman_neg", "02 0300 00 55 47 06", &[-5, 7, 7, -5]),
        ("huffman_hoja", "02 0100 43", &[3, 3, 3, 3, 3]),
        (
            "racha",
            "06 0200 0480 0140 0a80",
            &[2, 0, 0, 0, 0, -1, 0, 0],
        ),
        ("raw", "01 0100 ffff 0080", &[1, -1, -32768]),
        ("ceros", "05", &[0, 0, 0, 0]),
        (
            "rango",
            "03 0000000100ff0e3fc200000000000000000465bb3287300000d22b00001e",
            &[0, 1, -1, 2, 0, 0, 0, 0, 5, -300, 0, 0],
        ),
        (
            "rango8",
            "04 00006401fd300003bf1e2e00000e",
            &[101, 99, 99, 99, 102, 101],
        ),
    ];
    for (nombre, h, esperado) in casos {
        let v = decodificar_subbanda(&hex(h), esperado.len())
            .unwrap_or_else(|e| panic!("{nombre}: {e}"));
        assert_eq!(&v[..], *esperado, "{nombre}");
    }
}

/// El codificador de las pruebas da exactamente los vectores de rango de la especificación: el modelo y el
/// decodificador están bien emparejados.
#[test]
fn el_codificador_de_rango_reproduce_los_vectores() {
    let r = comun::subbanda(comun::Cod::Rango, &[0, 1, -1, 2, 0, 0, 0, 0, 5, -300, 0, 0]);
    assert_eq!(
        r,
        hex("03 0000000100ff0e3fc200000000000000000465bb3287300000d22b00001e")
    );
    // RANGO8 con base 100 (la especificación) en vez del primer valor: se escribe a mano.
    let mut b = 100i16.to_be_bytes().to_vec();
    b.extend([1i8, -2, 0, 0, 3, -1].iter().map(|&d| d as u8));
    let mut o = vec![4u8];
    o.extend(comun::rango_bytes(&b));
    assert_eq!(o, hex("04 00006401fd300003bf1e2e00000e"));
}

#[test]
fn sintesis_1d() {
    let o = lector_ecw::sintesis_1d(&[10.0, 20.0, 30.0], &[2.0, -2.0, 4.0]);
    assert_eq!(o, vec![8.0, 17.0, 20.0, 23.0, 29.0, 34.0]);
}

/// El archivo de §14.3 en hexadecimal.
pub const SINTETICO: &str = include_str!("sintetico.hex");

fn abrir() -> Ecw<Cursor<Vec<u8>>> {
    let b = hex(SINTETICO);
    assert_eq!(b.len(), 332);
    Ecw::desde(Cursor::new(b)).unwrap()
}

#[test]
fn archivo_sintetico_cabecera() {
    let e = abrir();
    let i = e.info();
    assert_eq!(
        (
            i.version,
            i.color,
            i.ancho,
            i.alto,
            i.bandas,
            i.niveles.len()
        ),
        (2, FormatoColor::Gris, 10, 7, 1, 2)
    );
    assert_eq!(
        (i.bloque_ancho, i.bloque_alto, i.escala, i.bloques),
        (4, 4, 1, 3)
    );
    assert_eq!(i.resoluciones(), vec![(3, 2), (5, 4), (10, 7)]);
    assert_eq!(i.niveles[0].pasos, vec![2]);
    assert_eq!(i.niveles[1].pasos, vec![3]);
    let g = &i.georreferencia;
    assert_eq!(
        (g.celda_x, g.celda_y, g.origen_x, g.origen_y),
        (0.5, -0.5, 1000.0, 2000.0)
    );
    assert_eq!(
        (g.datum.as_str(), g.proyeccion.as_str(), g.unidades),
        ("WGS84", "NUTM30", Unidades::Metros)
    );
    assert_eq!(g.epsg(), Some(32630));
    assert!(g.es_util());
    assert_eq!(i.georreferencia_de(1).celda_x, 1.0);
}

#[test]
fn archivo_sintetico_valores_intermedios() {
    let mut e = abrir();
    // El LL del nivel 0 (resolución 0), ya descuantizado.
    let ll = e.leer_bandas(0, 0, 0, 3, 2).unwrap();
    assert_eq!(ll[0], vec![174.0, 88.0, 130.0, 86.0, 118.0, 126.0]);
}

const NIVEL0: [u8; 20] = [
    172, 132, 89, 117, 127, 131, 116, 97, 116, 126, 83, 106, 121, 122, 121, 84, 102, 113, 123, 130,
];
const COMPLETA: [u8; 70] = [
    166, 161, 140, 104, 88, 115, 106, 131, 122, 127, 142, 144, 109, 115, 92, 97, 123, 117, 127,
    129, 130, 126, 120, 105, 102, 114, 119, 112, 126, 134, 104, 114, 112, 107, 102, 105, 123, 118,
    128, 116, 77, 100, 102, 113, 134, 116, 129, 117, 126, 115, 90, 88, 102, 118, 108, 112, 126,
    123, 128, 121, 81, 96, 98, 115, 113, 120, 125, 122, 132, 130,
];

fn gris(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks_exact(4)
        .map(|p| {
            assert!(p[0] == p[1] && p[1] == p[2] && p[3] == 255);
            p[0]
        })
        .collect()
}

#[test]
fn archivo_sintetico_salidas() {
    let mut e = abrir();
    let op = Opciones::default();
    assert_eq!(gris(&e.leer_rgba(1, 0, 0, 5, 4, &op).unwrap()), NIVEL0);
    assert_eq!(gris(&e.leer_rgba(2, 0, 0, 10, 7, &op).unwrap()), COMPLETA);
    // Fila 0 antes de redondear: los empates van a par.
    let b = e.leer_bandas(2, 0, 0, 10, 1).unwrap();
    assert_eq!(
        b[0],
        vec![166.0, 161.0, 139.5, 104.5, 87.5, 115.0, 106.5, 131.0, 122.5, 127.0]
    );
}

#[test]
fn archivo_sintetico_ventanas() {
    let mut e = abrir();
    let op = Opciones::default();
    for r in 0..=2usize {
        let (w, h) = e.info().tam_resolucion(r);
        let todo = gris(&e.leer_rgba(r, 0, 0, w, h, &op).unwrap());
        for y0 in 0..h {
            for x0 in 0..w {
                for (vw, vh) in [(1, 1), (2, 3), (w - x0, h - y0)] {
                    if x0 + vw > w || y0 + vh > h {
                        continue;
                    }
                    let v = gris(&e.leer_rgba(r, x0, y0, vw, vh, &op).unwrap());
                    let recorte: Vec<u8> = (y0..y0 + vh)
                        .flat_map(|y| (x0..x0 + vw).map(move |x| (y, x)))
                        .map(|(y, x)| todo[(y * w + x) as usize])
                        .collect();
                    assert_eq!(v, recorte, "r={r} ventana {x0},{y0} {vw}×{vh}");
                }
            }
        }
    }
    // La sugerida: [3,8)×[2,6) de la completa.
    let v = gris(&e.leer_rgba(2, 3, 2, 5, 4, &op).unwrap());
    let esperado: Vec<u8> = (2..6)
        .flat_map(|y| (3..8).map(move |x| COMPLETA[y * 10 + x]))
        .collect();
    assert_eq!(v, esperado);
}

#[test]
fn ventana_fuera_de_la_imagen() {
    let mut e = abrir();
    let op = Opciones::default();
    assert!(e.leer_rgba(2, 5, 0, 6, 1, &op).is_err());
    assert!(e.leer_rgba(3, 0, 0, 1, 1, &op).is_err());
    assert!(e.leer_rgba(0, 0, 0, 0, 1, &op).is_err());
}

#[test]
fn el_archivo_de_la_fase_1_es_el_mismo() {
    // El sintético de la fase 1, si está a mano (en el repositorio va el hexadecimal de arriba).
    if let Ok(p) = std::env::var("ECW_SINTETICO") {
        assert_eq!(std::fs::read(p).unwrap(), hex(SINTETICO));
    }
}
