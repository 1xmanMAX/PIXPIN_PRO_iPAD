//! Archivos rotos o maliciosos: errores claros, nunca un pánico, un bucle sin fin ni una reserva absurda.
//! Un «fuzz» ligero y repetible: bytes cambiados al azar, cortes en cada longitud y casos hechos a mano.

mod comun;
use comun::{Azar, Cod, Sintetico, TODOS};
use lector_ecw::{decodificar_subbanda, Ecw, Error, Opciones};
use std::io::Cursor;
use std::time::Instant;

/// Abre y lee todo lo que se deje; lo que importa es que vuelva (con o sin error).
fn intentar(b: Vec<u8>) {
    let Ok(mut e) = Ecw::desde(Cursor::new(b)) else {
        return;
    };
    let n = e.info().niveles.len();
    let op = Opciones {
        fondo_transparente: Some([255, 255, 255]),
    };
    for r in 0..=n {
        let (w, h) = e.info().tam_resolucion(r);
        // Solo lo razonable (un archivo cambiado puede decir que mide millones).
        let (vw, vh) = (w.min(300), h.min(300));
        let _ = e.leer_rgba(r, 0, 0, vw, vh, &op);
        let _ = e.leer_rgba(r, w - vw, h - vh, vw, vh, &op);
    }
    let _ = e.fondo_probable();
}

fn muestras() -> Vec<Vec<u8>> {
    let mut a = Azar(0xfeed);
    let mut v = vec![comun::hex(include_str!("../tests/sintetico.hex"))];
    for (i, &(w, h, n, nb, c)) in [
        (37u32, 23u32, 3usize, 3u16, 2u8),
        (20, 50, 2, 1, 1),
        (33, 33, 3, 4, 3),
    ]
    .iter()
    .enumerate()
    {
        let s = Sintetico::azar(&mut a, w, h, n, nb, c, (8, 8));
        v.push(s.escribir(|k| TODOS[(k + i) % 6]));
        v.push(s.escribir(|_| Cod::Huffman));
        v.push(s.escribir(|_| Cod::Rango));
    }
    v
}

#[test]
fn bytes_cambiados_al_azar() {
    let t = Instant::now();
    let mut a = Azar(0xdead_beef);
    for base in muestras() {
        for _ in 0..1000 {
            let mut b = base.clone();
            for _ in 0..1 + a.hasta(6) {
                let i = a.hasta(b.len() as u64) as usize;
                b[i] = match a.hasta(4) {
                    0 => 0,
                    1 => 0xff,
                    2 => b[i] ^ (1 << a.hasta(8)),
                    _ => a.sig() as u8,
                };
            }
            intentar(b);
        }
    }
    assert!(
        t.elapsed().as_secs() < 60,
        "demasiado lento: {:?}",
        t.elapsed()
    );
}

#[test]
fn cortes_en_cada_longitud() {
    for base in muestras() {
        for l in 0..base.len() {
            intentar(base[..l].to_vec());
        }
    }
}

#[test]
fn subbandas_al_azar() {
    let mut a = Azar(42);
    for _ in 0..20_000 {
        let n = 1 + a.hasta(300) as usize;
        let l = a.hasta(64) as usize;
        let mut b: Vec<u8> = (0..l).map(|_| a.sig() as u8).collect();
        if !b.is_empty() {
            b[0] = 1 + a.hasta(7) as u8;
        }
        let _ = decodificar_subbanda(&b, n);
    }
}

#[test]
fn huffman_malformados() {
    // Árbol que no acaba.
    assert!(decodificar_subbanda(&[2, 3, 0, 0, 0, 0], 4).is_err());
    // Recuento enorme.
    assert!(decodificar_subbanda(&[2, 0xff, 0xff, 0], 4).is_err());
    // Una cadena de internos más larga que el tope (sin acabar en hojas).
    let mut b = vec![2, 0, 0];
    b.extend(std::iter::repeat_n(0, 100_000));
    assert!(decodificar_subbanda(&b, 4096).is_err());
    // Árbol bien formado y muy profundo (peine): se decodifica sin desbordar la pila.
    let mut b = vec![2u8, 0, 0];
    for _ in 0..4000 {
        b.push(0);
        b.push(0x41);
    }
    b.push(0x42);
    b.extend([0xffu8; 600]);
    let _ = decodificar_subbanda(&b, 1);
    // Bits que se acaban antes de tiempo.
    assert!(decodificar_subbanda(&comun::hex("02 0300 00 55 47"), 4).is_err());
    // Hoja larga cortada.
    assert!(decodificar_subbanda(&[2, 1, 0, 0x80, 1], 4).is_err());
}

#[test]
fn tipos_y_tamanos_absurdos() {
    assert!(matches!(
        decodificar_subbanda(&[0], 4),
        Err(Error::Corrupto(_))
    ));
    assert!(matches!(
        decodificar_subbanda(&[9], 4),
        Err(Error::Corrupto(_))
    ));
    assert!(decodificar_subbanda(&[], 4).is_err());
    assert!(decodificar_subbanda(&[1, 0, 0], 4).is_err());
    assert!(decodificar_subbanda(&[6, 1, 0], 4).is_err());
    // Un rango vacío decodifica basura acotada o da error, pero vuelve.
    let _ = decodificar_subbanda(&[3], 4096);
    let _ = decodificar_subbanda(&[4], 4096);

    let base = comun::hex(include_str!("../tests/sintetico.hex"));
    let con = |i: usize, v: &[u8]| {
        let mut b = base.clone();
        b[i..i + v.len()].copy_from_slice(v);
        Ecw::desde(Cursor::new(b))
    };
    assert!(matches!(con(0, &[0x66]), Err(Error::NoEsEcw)));
    assert!(matches!(con(1, &[3]), Err(Error::VersionNoSoportada(3))));
    assert!(matches!(con(1, &[7]), Err(Error::VersionNoSoportada(7))));
    assert!(matches!(con(2, &[2]), Err(Error::NoSoportado(_))));
    // Tamaño enorme: los niveles ya no cuadran.
    assert!(con(6, &[0x7f, 0xff, 0xff, 0xff]).is_err());
    assert!(matches!(
        con(6, &[0xff, 0xff, 0xff, 0xff]),
        Err(Error::Limite(_))
    ));
    // Bloques gigantes.
    assert!(matches!(
        con(18, &[0xff, 0xff, 0xff, 0xff]),
        Err(Error::Limite(_))
    ));
    // 200 bandas.
    assert!(matches!(con(14, &[0, 200]), Err(Error::Limite(_))));
    // Tabla de bloques que se sale del archivo.
    assert!(con(151, &[0x40]).is_err());
    assert!(matches!(
        Ecw::desde(Cursor::new(vec![0x65])),
        Err(Error::NoEsEcw)
    ));
    assert!(matches!(
        Ecw::desde(Cursor::new(vec![])),
        Err(Error::NoEsEcw)
    ));
}
