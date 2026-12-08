//! **PDFs inventados para medir** (dic-2026, docs/procesadores.md): el banco que el usuario lanza en su teléfono
//! (Ajustes → Rendimiento → «Medir este teléfono») y `examples/procesador.rs` necesitan páginas que se parezcan a las de
//! verdad sin usar ningún archivo de nadie. Se generan aquí, con una semilla fija, en unos milisegundos:
//!
//! - [Muestra::Texto]: un A4 de texto denso (70 renglones de 9 puntos en Helvetica);
//! - [Muestra::Plano]: un A2 con rejilla, 30 000 trazos finos y 800 rótulos (un plano corriente);
//! - [Muestra::Foto]: un A4 con una foto de 800×600 (degradado con ruido) y un pie.
//!
//! Son más pequeños que los de `examples/teselas.rs` para que el banco quepa en unos segundos en un teléfono de gama
//! baja; la forma del trabajo (glifos, líneas finas, remuestreo de una imagen) es la misma.

use std::fmt::Write as _;

/// Qué página inventar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Muestra {
    Texto,
    Plano,
    Foto,
}

impl Muestra {
    pub const TODAS: [Muestra; 3] = [Muestra::Texto, Muestra::Plano, Muestra::Foto];

    pub fn nombre(self) -> &'static str {
        match self {
            Muestra::Texto => "texto",
            Muestra::Plano => "plano",
            Muestra::Foto => "foto",
        }
    }

    /// 0, 1, 2 (el número que pasa la app por JNI).
    pub fn de(n: i32) -> Option<Muestra> {
        Muestra::TODAS.get(usize::try_from(n).ok()?).copied()
    }
}

const PALABRAS: &[&str] = &[
    "obra",
    "plano",
    "estructura",
    "cimiento",
    "columna",
    "viga",
    "losa",
    "muro",
    "acero",
    "concreto",
    "presupuesto",
    "partida",
    "metrado",
    "ventana",
    "puerta",
    "escalera",
    "techo",
    "drenaje",
    "tuberia",
    "electrico",
    "sanitario",
    "proyecto",
    "memoria",
    "calculo",
    "diseno",
    "norma",
    "carga",
    "sismo",
    "zapata",
    "encofrado",
];

/// xorshift: el mismo PDF en todas partes.
struct Azar(u64);

impl Azar {
    fn hasta(&mut self, n: usize) -> usize {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x % n.max(1) as u64) as usize
    }
}

fn renglon(c: &mut String, x: f64, y: f64, tam: f64, texto: &str) {
    let _ = writeln!(c, "BT /F1 {tam} Tf {x:.1} {y:.1} Td ({texto}) Tj ET");
}

/// El PDF de la muestra `m` (unos KB; la foto, unos cientos).
pub fn pdf(m: Muestra) -> Vec<u8> {
    let mut az = Azar(0x5eed_1234_9876_abcd);
    let mut c = String::new();
    let mut imagen = None;
    let (w, h) = match m {
        Muestra::Texto => {
            for k in 0..70 {
                let mut s = String::new();
                while s.len() < 105 {
                    s.push_str(PALABRAS[az.hasta(PALABRAS.len())]);
                    s.push(' ');
                }
                renglon(&mut c, 40.0, 800.0 - k as f64 * 11.0, 9.0, &s);
            }
            (595.0, 842.0)
        }
        Muestra::Plano => {
            let (w, h) = (1684.0, 1191.0);
            c.push_str("0.2 w 0 0 0 RG\n");
            for i in 0..=80 {
                let x = i as f64 * w / 80.0;
                let _ = writeln!(c, "{x:.2} 0 m {x:.2} {h} l S");
            }
            for i in 0..=56 {
                let y = i as f64 * h / 56.0;
                let _ = writeln!(c, "0 {y:.2} m {w} {y:.2} l S");
            }
            c.push_str("0.35 w 0.1 0.1 0.5 RG\n");
            for _ in 0..30_000 {
                let x = az.hasta(16_800) as f64 / 10.0;
                let y = az.hasta(11_900) as f64 / 10.0;
                let dx = (az.hasta(400) as f64 - 200.0) / 10.0;
                let dy = (az.hasta(400) as f64 - 200.0) / 10.0;
                let _ = writeln!(c, "{x:.1} {y:.1} m {:.1} {:.1} l S", x + dx, y + dy);
            }
            c.push_str("0 g\n");
            for _ in 0..800 {
                let x = az.hasta(16_000) as f64 / 10.0;
                let y = az.hasta(11_800) as f64 / 10.0;
                let t = format!("{} {}", PALABRAS[az.hasta(PALABRAS.len())], az.hasta(999));
                renglon(&mut c, x, y, 4.0 + az.hasta(4) as f64, &t);
            }
            (w, h)
        }
        Muestra::Foto => {
            let (iw, ih) = (800usize, 600usize);
            let mut px = Vec::with_capacity(iw * ih * 3);
            for y in 0..ih {
                for x in 0..iw {
                    px.extend_from_slice(&[(x * 255 / iw) as u8, (y * 255 / ih) as u8, (az.hasta(64) + 96) as u8]);
                }
            }
            imagen = Some((iw, ih, miniz_oxide::deflate::compress_to_vec_zlib(&px, 6)));
            c.push_str("q 555 0 0 416 20 380 cm /Im1 Do Q\n");
            renglon(&mut c, 20.0, 360.0, 10.0, "Foto inventada para el banco");
            (595.0, 842.0)
        }
    };
    escribir(&c, w, h, imagen)
}

/// Un PDF de una página: catálogo, páginas, la página, Helvetica, el contenido y, si hay, la imagen (Flate).
fn escribir(contenido: &str, w: f64, h: f64, imagen: Option<(usize, usize, Vec<u8>)>) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut ofs = Vec::new();
    let mut obj = |out: &mut Vec<u8>, cuerpo: &[u8]| {
        ofs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", ofs.len()).as_bytes());
        out.extend_from_slice(cuerpo);
        out.extend_from_slice(b"\nendobj\n");
    };
    let xobj = if imagen.is_some() { " /XObject << /Im1 6 0 R >>" } else { "" };
    obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    obj(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    obj(
        &mut out,
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents 5 0 R /Resources << /Font << /F1 4 0 R >>{xobj} >> >>").as_bytes(),
    );
    obj(&mut out, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    let mut flujo = format!("<< /Length {} >>\nstream\n", contenido.len()).into_bytes();
    flujo.extend_from_slice(contenido.as_bytes());
    flujo.extend_from_slice(b"\nendstream");
    obj(&mut out, &flujo);
    if let Some((iw, ih, datos)) = imagen {
        let mut f = format!(
            "<< /Type /XObject /Subtype /Image /Width {iw} /Height {ih} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
            datos.len()
        )
        .into_bytes();
        f.extend_from_slice(&datos);
        f.extend_from_slice(b"\nendstream");
        obj(&mut out, &f);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", ofs.len() + 1).as_bytes());
    for o in &ofs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", ofs.len() + 1).as_bytes());
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_muestras_se_abren_y_se_pintan() {
        for m in Muestra::TODAS {
            let d = crate::Documento::desde_bytes(pdf(m), None).expect(m.nombre());
            let l = d.lista_de_dibujo(0).expect("lista");
            assert!(l.ordenes.len() > 1, "{}: {} órdenes", m.nombre(), l.ordenes.len());
            let (_, _, px, inf) = crate::dibujo::dibujar_pagina(&d, 0, 0.5).unwrap();
            assert_eq!(inf.avisos, 0, "{}", m.nombre());
            assert!(px.chunks_exact(4).any(|p| p[0] < 200), "{}: algo pintado", m.nombre());
        }
    }
}
