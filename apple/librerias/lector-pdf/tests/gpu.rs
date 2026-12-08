//! **El dibujo por GPU** (fase 1, dic-2026; ver docs/gpu.md): que la traducción de la lista a vello da **lo mismo que el
//! pintor** de siempre tesela a tesela (diferencia de píxeles con umbral), que **el texto no se mueve** (< 0,5 px de
//! pantalla entre la hoja base y las teselas, como `teselas.rs`), y que lo que no se traduce cae al pintor sin que se
//! note. Con la opción `vello-cpu` siempre (la traducción rasterizada en la CPU); con `gpu`, además en la GPU si hay un
//! adaptador (en una máquina sin GPU, uno de software con `PIXPIN_GPU_SOFTWARE=1`: lavapipe/llvmpipe, WARP).
//!
//!   cargo test --release --features "vello-cpu gpu" --test gpu -- --nocapture
//!
//! PDFs inventados aquí.
#![cfg(feature = "vello-cpu")]

mod comun;
use comun::*;
use pixpinpdf::dibujo::dibujar_pagina;
use pixpinpdf::dibujo::teselas::{self, Tesela};
use pixpinpdf::gpu;
use pixpinpdf::Documento;

fn pdf(contenido: &str, ancho: f64, alto: f64, extra: impl FnOnce(&mut Escritor) -> Vec<(&'static str, V)>) -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica")), ("Encoding", nm("WinAnsiEncoding"))]));
    let mas = extra(&mut w);
    let cont = w.flujo(vec![], contenido.as_bytes());
    let raiz = w.reservar();
    let mut res = vec![("Font", d(vec![("F1", r(f1))]))];
    res.extend(mas);
    let p = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(raiz)), ("Contents", r(cont)), ("MediaBox", rect(0.0, 0.0, ancho, alto)), ("Resources", d(res))]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(p)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(&Opciones::default())
}

/// Una página con todo lo que la traducción cubre: 2 500 rayas finas (rectas y oblicuas, para el índice), trazos
/// gruesos con extremos, uniones y guiones, rectángulos de color, par-impar, curvas, recortes anidados, un grupo
/// aislado con alfa y texto.
fn variada() -> Vec<u8> {
    let mut az = Azar(2026);
    let mut c = String::from("0.25 w 0.1 0.1 0.4 RG\n");
    for k in 0..2500 {
        let x = az.hasta(3900) as f64 / 10.0;
        let y = az.hasta(2900) as f64 / 10.0;
        match k % 4 {
            0 => c.push_str(&format!("{x} {y} m {} {y} l S\n", x + az.hasta(300) as f64 / 10.0)),
            1 => c.push_str(&format!("{x} {y} m {x} {} l S\n", y + az.hasta(300) as f64 / 10.0)),
            2 => c.push_str(&format!("{x} {y} m {} {} l S\n", x + az.hasta(80) as f64 / 10.0 - 4.0, y + az.hasta(80) as f64 / 10.0 - 4.0)),
            _ => c.push_str(&format!("{:.2} {:.2} 0.3 rg {x} {y} 3 2 re f\n", az.hasta(100) as f64 / 100.0, az.hasta(100) as f64 / 100.0)),
        }
    }
    c.push_str("q 4 w 1 J 1 j 0.8 0.2 0.1 RG 30 30 m 120 90 l 200 40 l S Q\n");
    c.push_str("q 3 w 0 J 0 j 10 M 0.1 0.6 0.2 RG [6 3] 0 d 220 30 m 380 120 l S Q\n");
    c.push_str("q 2 w 2 J 2 j 0.5 0 0.5 RG 40 200 m 90 260 140 140 190 220 c S Q\n");
    c.push_str("q 0.9 0.6 0 rg 250 150 m 350 150 l 350 250 l 250 250 l h 270 170 m 330 170 l 330 230 l 270 230 l h f* Q\n");
    c.push_str("q 60 60 m 340 70 l 300 260 l h W n 80 80 260 160 re W n 0 0 1 rg 0 0 400 300 re f Q\n");
    c.push_str("q /G Do Q\n0 g\n");
    for k in 0..16 {
        c.push_str(&linea(13.37 + k as f64 * 0.31, 285.0 - k as f64 * 15.1, 9.0 + (k % 3) as f64, b"Texto de prueba 0123 Hamburgo"));
    }
    pdf(&c, 400.0, 300.0, move |w| {
        let g = w.flujo(
            vec![
                ("Type", nm("XObject")),
                ("Subtype", nm("Form")),
                ("BBox", rect(0.0, 0.0, 400.0, 300.0)),
                ("Group", d(vec![("S", nm("Transparency")), ("I", V::B(true))])),
                ("Resources", d(vec![("ExtGState", d(vec![("H", d(vec![("ca", V::F(0.5))]))]))])),
            ],
            b"/H gs 1 0 0 rg 100 100 150 80 re f 0 1 0 rg 160 120 150 80 re f",
        );
        vec![("XObject", d(vec![("G", r(g))]))]
    })
}

/// (media de la diferencia por canal, máxima, fracción de canales que difieren más de 64).
fn diferencia(a: &[u8], b: &[u8]) -> (f64, u8, f64) {
    let (mut s, mut mx, mut grandes) = (0u64, 0u8, 0u64);
    for (x, y) in a.iter().zip(b) {
        let d = x.abs_diff(*y);
        s += d as u64;
        mx = mx.max(d);
        grandes += (d > 64) as u64;
    }
    (s as f64 / a.len() as f64, mx, grandes as f64 / a.len() as f64)
}

/// Todas las teselas de la página a `escala`, por el pintor (`cpu`) y por `otro`, y lo peor de su diferencia.
fn comparar(doc: &Documento, escala: f64, mut otro: impl FnMut(Tesela, &mut [u8])) -> (f64, u8, f64) {
    let (pw, ph) = doc.pagina(0).unwrap().tamano();
    let ts = teselas::cubren([0.0, 0.0, pw, ph], pw, ph, escala, 256);
    let n = 256 * 256 * 4;
    let (mut a, mut b) = (vec![0u8; n], vec![0u8; n]);
    let (mut media, mut mx, mut grandes) = (0.0, 0u8, 0.0f64);
    for t in &ts {
        teselas::pintar_tesela(doc, 0, escala, 256, *t, &mut a, Some([255; 4]), None).unwrap();
        otro(*t, &mut b);
        let (m, x, g) = diferencia(&a, &b);
        media += m / ts.len() as f64;
        mx = mx.max(x);
        grandes = grandes.max(g);
    }
    (media, mx, grandes)
}

/// Umbral de «lo mismo»: el antialias de vello (cobertura analítica exacta) y el de tiny-skia (a 1/4 de píxel, y los
/// glifos supermuestreados) no dan los mismos bits en los bordes; de media, menos de 1,5 niveles de 255 por canal, y
/// menos del 1 % de canales con más de 64 de diferencia (bordes de letra y de raya oblicua).
const MEDIA_MAX: f64 = 1.5;
const GRANDES_MAX: f64 = 0.01;

#[test]
fn la_traduccion_da_lo_mismo_que_el_pintor() {
    let doc = Documento::desde_bytes(variada(), None).unwrap();
    assert!(doc.lista_de_dibujo(0).unwrap().ordenes.len() > 2500);
    for escala in [1.0, 2.37, 4.0, 9.1] {
        let (media, mx, grandes) = comparar(&doc, escala, |t, b| {
            gpu::pintar_tesela_vello_cpu(&doc, 0, escala, 256, t, b, Some([255; 4])).unwrap().expect("todo se traduce");
        });
        eprintln!("vello_cpu a ×{escala}: media {media:.3}, máxima {mx}, canales > 64: {:.4} %", grandes * 100.0);
        assert!(media < MEDIA_MAX && grandes < GRANDES_MAX, "a ×{escala}: media {media}, grandes {grandes}");
    }
}

fn centroide(v: &[u8], w: usize, r: [usize; 4]) -> (f64, f64) {
    let (mut sx, mut sy, mut s) = (0.0, 0.0, 0.0);
    for y in r[1]..r[3] {
        for x in r[0]..r[2] {
            let o = (y * w + x) * 4;
            let tinta = 765.0 - (v[o] as f64 + v[o + 1] as f64 + v[o + 2] as f64);
            sx += tinta * (x as f64 + 0.5);
            sy += tinta * (y as f64 + 0.5);
            s += tinta;
        }
    }
    assert!(s > 0.0, "sin tinta");
    (sx / s, sy / s)
}

/// El peor desplazamiento (px de pantalla) del texto entre la hoja base (CPU, letras finas) y las teselas de `pintar`
/// en los niveles 1–6, y entre niveles seguidos. Como `teselas.rs::el_texto_no_se_mueve_entre_la_hoja_y_las_teselas`.
fn texto_quieto(mut pintar: impl FnMut(&Documento, f64, Tesela, &mut [u8])) -> (f64, f64) {
    let palabras: Vec<(f64, f64, &str)> = vec![(17.31, 170.77, "Hamburgo"), (120.48, 170.77, "kilo"), (33.93, 121.06, "PinDesk"), (151.11, 88.52, "cota"), (61.7, 40.33, "zapata"), (201.06, 23.9, "123,45")];
    let mut c = String::from("0 g\n");
    for (x, y, p) in &palabras {
        c.push_str(&linea(*x, *y, 11.0, p.as_bytes()));
    }
    let doc = Documento::desde_bytes(pdf(&c, 300.0, 200.0, |_| vec![]), None).unwrap();
    let s0 = 1.37;
    let (bw, _, base, _) = dibujar_pagina(&doc, 0, s0).unwrap();
    let cajas: Vec<[f64; 4]> = palabras.iter().map(|(x, y, p)| [x - 3.0, 200.0 - y - 12.0, x + p.len() as f64 * 7.0 + 3.0, 200.0 - y + 4.0]).collect();
    let centro = |escala: f64, ox: i64, oy: i64, w: usize, v: &[u8], caja: [f64; 4]| {
        let r = [
            ((caja[0] * escala).floor() as i64 - ox).max(0) as usize,
            ((caja[1] * escala).floor() as i64 - oy).max(0) as usize,
            ((caja[2] * escala).ceil() as i64 - ox) as usize,
            ((caja[3] * escala).ceil() as i64 - oy) as usize,
        ];
        let (cx, cy) = centroide(v, w, r);
        ((cx + ox as f64) / escala, (cy + oy as f64) / escala)
    };
    let (mut peor, mut peor_entre) = (0.0f64, 0.0f64);
    let mut antes: Option<Vec<(f64, f64)>> = None;
    for nivel in 1..=6 {
        let s1 = s0 * teselas::factor(nivel);
        let mut ahora = Vec::new();
        for caja in &cajas {
            let b = centro(s0, 0, 0, bw as usize, &base, *caja);
            let ts = teselas::cubren(*caja, 300.0, 200.0, s1, 256);
            let (x0, y0) = (ts.iter().map(|t| t.x).min().unwrap(), ts.iter().map(|t| t.y).min().unwrap());
            let (x1, y1) = (ts.iter().map(|t| t.x).max().unwrap(), ts.iter().map(|t| t.y).max().unwrap());
            let w = ((x1 - x0 + 1) * 256) as usize;
            let h = ((y1 - y0 + 1) * 256) as usize;
            let mut todo = vec![0u8; w * h * 4];
            let mut una = vec![0u8; 256 * 256 * 4];
            for t in &ts {
                pintar(&doc, s1, *t, &mut una);
                let (ox, oy) = (((t.x - x0) * 256) as usize, ((t.y - y0) * 256) as usize);
                for f in 0..256 {
                    let d0 = ((oy + f) * w + ox) * 4;
                    todo[d0..d0 + 1024].copy_from_slice(&una[f * 1024..(f + 1) * 1024]);
                }
            }
            let t = centro(s1, x0 * 256, y0 * 256, w, &todo, *caja);
            peor = peor.max(((b.0 - t.0).powi(2) + (b.1 - t.1).powi(2)).sqrt() * s1);
            ahora.push(t);
        }
        if let Some(a) = &antes {
            for (p, q) in a.iter().zip(&ahora) {
                peor_entre = peor_entre.max(((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt() * s1);
            }
        }
        antes = Some(ahora);
    }
    (peor, peor_entre)
}

#[test]
fn el_texto_no_se_mueve_con_la_traduccion() {
    let (peor, entre) = texto_quieto(|doc, s, t, b| {
        gpu::pintar_tesela_vello_cpu(doc, 0, s, 256, t, b, Some([255; 4])).unwrap().unwrap();
    });
    eprintln!("vello_cpu: texto hoja→tesela {peor:.3} px, entre niveles {entre:.3} px");
    assert!(peor < 0.5 && entre < 0.5, "{peor} / {entre}");
}

#[test]
fn lo_que_no_se_traduce_lo_pinta_el_pintor() {
    // Un sombreado axial y un modo de mezcla: la traducción dice que no y `gpu::pintar_tesela` da lo del pintor.
    let c = "q 0 0 200 100 re W n /S sh Q q /M gs 1 0 0 rg 20 20 60 60 re f Q";
    let doc = Documento::desde_bytes(
        pdf(c, 200.0, 100.0, |w| {
            let f = w.obj(d(vec![("FunctionType", n(2)), ("Domain", a(vec![n(0), n(1)])), ("C0", a(vec![n(1), n(1), n(0)])), ("C1", a(vec![n(0), n(0), n(1)])), ("N", n(1))]));
            let sh = w.obj(d(vec![("ShadingType", n(2)), ("ColorSpace", nm("DeviceRGB")), ("Coords", a(vec![n(0), n(0), n(200), n(0)])), ("Function", r(f))]));
            vec![("Shading", d(vec![("S", r(sh))])), ("ExtGState", d(vec![("M", d(vec![("BM", nm("Multiply"))]))]))]
        }),
        None,
    )
    .unwrap();
    let mut b = vec![0u8; 256 * 256 * 4];
    let t = Tesela { x: 0, y: 0 };
    assert!(gpu::pintar_tesela_vello_cpu(&doc, 0, 1.0, 256, t, &mut b, Some([255; 4])).unwrap().is_err());
    let mut a = vec![0u8; 256 * 256 * 4];
    teselas::pintar_tesela(&doc, 0, 1.0, 256, t, &mut a, Some([255; 4]), None).unwrap();
    let (inf, via) = gpu::pintar_tesela(&doc, 0, 1.0, 256, t, &mut b, Some([255; 4]), None).unwrap();
    assert!(matches!(via, gpu::Via::Cpu(_)), "{via:?}");
    assert_eq!(a, b, "por la CPU, los mismos bits que el pintor");
    assert!(inf.pintadas > 0);
    // Y una tesela inválida es un error, no un pánico.
    assert!(gpu::pintar_tesela(&doc, 0, f64::NAN, 256, t, &mut b, None, None).is_err());
}

/// **En la GPU de verdad** (opción `gpu`): si hay adaptador. Lo mismo que el pintor, el texto quieto, y lo que tarda.
#[cfg(feature = "gpu")]
#[test]
fn en_la_gpu_da_lo_mismo_que_el_pintor() {
    let software = std::env::var("PIXPIN_GPU_SOFTWARE").map(|v| v == "1").unwrap_or(false);
    let t0 = std::time::Instant::now();
    let e = gpu::preparar(0, software, true);
    let arranque = t0.elapsed().as_secs_f64() * 1e3;
    let gpu::Estado::Listo(desc) = e else {
        eprintln!("sin GPU utilizable ({e:?}): con PIXPIN_GPU_SOFTWARE=1 y lavapipe se prueba igual (ver docs/gpu.md)");
        return;
    };
    eprintln!("GPU: {desc}; arranque (con la compilación de sombreadores) {arranque:.0} ms");
    gpu::reiniciar_medidas();
    let doc = Documento::desde_bytes(variada(), None).unwrap();
    for escala in [1.0, 2.37, 4.0, 9.1] {
        let (media, mx, grandes) = comparar(&doc, escala, |t, b| {
            let (_, via) = gpu::pintar_tesela(&doc, 0, escala, 256, t, b, Some([255; 4]), None).unwrap();
            assert_eq!(via, gpu::Via::Gpu, "a ×{escala}, {t:?}");
        });
        eprintln!("GPU a ×{escala}: media {media:.3}, máxima {mx}, canales > 64: {:.4} %", grandes * 100.0);
        assert!(media < MEDIA_MAX && grandes < GRANDES_MAX, "a ×{escala}: media {media}, grandes {grandes}");
    }
    let (peor, entre) = texto_quieto(|doc, s, t, b| {
        let (_, via) = gpu::pintar_tesela(doc, 0, s, 256, t, b, Some([255; 4]), None).unwrap();
        assert_eq!(via, gpu::Via::Gpu);
    });
    eprintln!("GPU: texto hoja→tesela {peor:.3} px, entre niveles {entre:.3} px");
    assert!(peor < 0.5 && entre < 0.5, "{peor} / {entre}");
    let m = gpu::medidas();
    eprintln!("GPU: {} teselas, {:.2} ms de media ({:.2} ms traduciendo); memoria de la GPU {:?}", m.teselas_gpu, m.ns_gpu as f64 / m.teselas_gpu.max(1) as f64 / 1e6, m.ns_traducir as f64 / m.teselas_gpu.max(1) as f64 / 1e6, gpu::memoria_gpu());
    // Y apagada, vuelve a la CPU sin más.
    gpu::apagar();
    let mut b = vec![0u8; 256 * 256 * 4];
    let (_, via) = gpu::pintar_tesela(&doc, 0, 2.0, 256, Tesela { x: 0, y: 0 }, &mut b, Some([255; 4]), None).unwrap();
    assert!(matches!(via, gpu::Via::Cpu(_)));
}
