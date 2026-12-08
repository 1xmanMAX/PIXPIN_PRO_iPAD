//! **Banco de los niveles de optimización del lector** (6-dic-2026, `app/.../pdf/NivelesDelPdf.kt`,
//! docs/niveles-del-pdf.md): un **plano A3 apaisado muy vectorial, inventado aquí** (rejilla, 220 000 trazos finos,
//! 400 zonas rayadas de 40 líneas, 4 000 rótulos), y un paseo de **dos segundos a 4×** con el dedo sobre él, en un
//! teléfono de 1080 × 2340 (la hoja a 1080 px de ancho en la lista), con lo que hace el lector en cada nivel: cada
//! cuánto planea al moverse, el anillo, el nivel de arriba, el presupuesto, lo basto de las teselas al moverse, las capas
//! que dibuja y, en el 10, el modo imagen (una sola imagen de lo que se ve, al parar).
//!
//!   cargo run --release --example niveles
//!
//! Lo que dice, por nivel: las teselas pintadas **al moverse** y lo que cuesta pintarlas (en un hilo de este PC: en el
//! teléfono van en 2–4 hilos de fondo, y un núcleo de teléfono medio tarda 2–4 veces más), el trabajo de pintar por
//! fotograma (lo anterior entre los 120 fotogramas), la peor tanda de un plan, las teselas dibujadas por fotograma en el
//! hilo de la pantalla (cada una, una textura y una orden), las capas, y **al parar**, lo que falta pintar para verlo
//! nítido. La planificación es la del lector (`TeselasDelPdf.plan`): lo que se ve, el anillo, el nivel de abajo y el
//! centro del de arriba, hasta el presupuesto.

#[path = "../tests/comun/mod.rs"]
mod comun;

use comun::*;
use pixpinpdf::Documento;
use std::collections::HashSet;
use std::time::Instant;

const LADO: f64 = 256.0;
const PANTALLA: (f64, f64) = (1080.0, 2340.0);
const ZOOM: f64 = 4.0;
const FOTOGRAMAS: usize = 120;
const FOTOGRAMA_MS: f64 = 1000.0 / 60.0;
/// El presupuesto de un plan en un teléfono de 4 GB (`TeselasDelPdf.presupuesto`).
const PRESUPUESTO: usize = 409;

/// Los niveles del lector (los de `NivelesDelPdf`): planear cada (ms, `u64::MAX` nunca), anillo, arriba, presupuesto,
/// escalones más bastas al moverse, capas al moverse (`usize::MAX` todas), espera al parar, modo imagen.
struct Nivel(u64, f64, bool, f64, i32, usize, u64, bool);
const NUNCA: u64 = u64::MAX;
const TODAS: usize = usize::MAX;
const NIVELES: [Nivel; 11] = [
    Nivel(50, 0.5, true, 1.0, 0, TODAS, 0, false),
    Nivel(50, 0.5, false, 1.0, 0, TODAS, 0, false),
    Nivel(80, 0.5, false, 0.8, 0, TODAS, 0, false),
    Nivel(120, 0.25, false, 0.6, 0, 2, 0, false),
    Nivel(120, 0.25, false, 0.5, 1, 2, 0, false),
    Nivel(200, 0.15, false, 0.4, 1, 2, 0, false),
    Nivel(250, 0.0, false, 0.3, 2, 1, 0, false),
    Nivel(400, 0.0, false, 0.25, 2, 1, 0, false),
    Nivel(NUNCA, 0.0, false, 0.25, 0, 1, 0, false),
    Nivel(NUNCA, 0.0, false, 0.2, 0, 1, 200, false),
    Nivel(NUNCA, 0.0, false, 0.2, 0, 0, 160, true),
];

fn doc_de(contenido: String, ancho: f64, alto: f64) -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica")), ("Encoding", nm("WinAnsiEncoding"))]));
    let cont = w.flujo(vec![], contenido.as_bytes());
    let raiz = w.reservar();
    let res = vec![("Font", d(vec![("F1", r(f1))]))];
    let p = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(raiz)), ("Contents", r(cont)), ("MediaBox", rect(0.0, 0.0, ancho, alto)), ("Resources", d(res))]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(p)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(&Opciones { comprimir: true, ..Default::default() })
}

/// **El plano A3 sintético**: apaisado (1191 × 842 pt), rejilla, 220 000 trazos finos, 400 zonas rayadas y 4 000 rótulos.
pub fn plano_a3() -> Vec<u8> {
    let (w, h) = (1191.0, 842.0);
    let mut az = Azar(0xa3a3_5eed_0042_1234);
    let mut c = String::with_capacity(12 << 20);
    c.push_str("0.15 w 0.4 0.4 0.4 RG\n");
    for i in 0..=100 {
        let x = i as f64 * w / 100.0;
        c.push_str(&format!("{x:.2} 0 m {x:.2} {h} l S\n"));
    }
    for i in 0..=70 {
        let y = i as f64 * h / 70.0;
        c.push_str(&format!("0 {y:.2} m {w} {y:.2} l S\n"));
    }
    c.push_str("0.25 w 0.05 0.05 0.3 RG\n");
    for _ in 0..220_000 {
        let x = (az.hasta(11_900) as f64) / 10.0;
        let y = (az.hasta(8_400) as f64) / 10.0;
        let dx = (az.hasta(200) as f64 - 100.0) / 10.0;
        let dy = (az.hasta(200) as f64 - 100.0) / 10.0;
        c.push_str(&format!("{x:.1} {y:.1} m {:.1} {:.1} l S\n", x + dx, y + dy));
    }
    // Las tramas: 400 zonas de 40 rayas en diagonal, recortadas a su rectángulo.
    c.push_str("0.1 w 0.3 0.1 0.1 RG\n");
    for _ in 0..400 {
        let x = (az.hasta(11_400) as f64) / 10.0;
        let y = (az.hasta(8_000) as f64) / 10.0;
        let (zw, zh) = (20.0 + az.hasta(300) as f64 / 10.0, 20.0 + az.hasta(300) as f64 / 10.0);
        c.push_str(&format!("q {x:.1} {y:.1} {zw:.1} {zh:.1} re W n\n"));
        for k in 0..40 {
            let o = k as f64 * (zw + zh) / 40.0;
            c.push_str(&format!("{:.1} {y:.1} m {:.1} {:.1} l S\n", x + o, x + o - zh, y + zh));
        }
        c.push_str("Q\n");
    }
    c.push_str("0 g\n");
    for _ in 0..4_000 {
        let x = (az.hasta(11_500) as f64) / 10.0;
        let y = (az.hasta(8_300) as f64) / 10.0;
        let p = PALABRAS[az.hasta(PALABRAS.len())];
        c.push_str(&linea(x, y, 2.5 + az.hasta(4) as f64, format!("{p} {}", az.hasta(999)).as_bytes()));
    }
    doc_de(c, w, h)
}

/// Como `TeselasDelPdf.nivelPara` (tolerancia 1,08).
fn nivel_para(aumento: f64) -> i32 {
    let o = aumento / 1.08;
    if o <= 1.0 { 0 } else { (2.0 * o.log2() - 1e-9).ceil() as i32 }
}
fn factor(n: i32) -> f64 { 2f64.powf(n as f64 / 2.0) }

#[derive(Clone, Copy)]
struct Caja { l: f64, t: f64, r: f64, b: f64 }

/// Las teselas (nivel, x, y) que cubren `z` (en píxeles de la hoja), del centro afuera, como `TeselasDelPdf.cubren`.
fn cubren(n: i32, z: Caja, ancho: f64, alto: f64) -> Vec<(i32, i64, i64)> {
    let f = factor(n);
    let cols = (ancho * f / LADO).ceil() as i64;
    let filas = (alto * f / LADO).ceil() as i64;
    let x0 = ((z.l * f / LADO).floor() as i64).clamp(0, cols - 1);
    let y0 = ((z.t * f / LADO).floor() as i64).clamp(0, filas - 1);
    let x1 = (((z.r * f / LADO).ceil() as i64) - 1).clamp(x0, cols - 1);
    let y1 = (((z.b * f / LADO).ceil() as i64) - 1).clamp(y0, filas - 1);
    let (cx, cy) = ((z.l + z.r) / 2.0 * f / LADO, (z.t + z.b) / 2.0 * f / LADO);
    let mut v = Vec::new();
    for y in y0..=y1 { for x in x0..=x1 { v.push((n, x, y)); } }
    v.sort_by(|a, b| {
        let da = (a.1 as f64 + 0.5 - cx).powi(2) + (a.2 as f64 + 0.5 - cy).powi(2);
        let db = (b.1 as f64 + 0.5 - cx).powi(2) + (b.2 as f64 + 0.5 - cy).powi(2);
        da.partial_cmp(&db).unwrap()
    });
    v
}

/// Como `TeselasDelPdf.plan`.
fn plan(n: i32, z: Caja, ancho: f64, alto: f64, presupuesto: usize, margen: f64, arriba: bool) -> Vec<(i32, i64, i64)> {
    if n <= 0 { return vec![]; }
    let mut salida: Vec<(i32, i64, i64)> = Vec::new();
    let mut vistas = HashSet::new();
    let mut mas = |v: Vec<(i32, i64, i64)>, siempre: bool, salida: &mut Vec<(i32, i64, i64)>| {
        for k in v { if !siempre && salida.len() >= presupuesto { return; } if vistas.insert(k) { salida.push(k); } }
    };
    mas(cubren(n, z, ancho, alto), true, &mut salida);
    if margen > 0.0 {
        let (mx, my) = ((z.r - z.l) * margen, (z.b - z.t) * margen);
        let e = Caja { l: (z.l - mx).max(0.0), t: (z.t - my).max(0.0), r: (z.r + mx).min(ancho), b: (z.b + my).min(alto) };
        mas(cubren(n, e, ancho, alto), false, &mut salida);
    }
    if n - 1 >= 1 { mas(cubren(n - 1, z, ancho, alto), false, &mut salida); }
    if arriba {
        let (mx, my) = ((z.r - z.l) / 4.0, (z.b - z.t) / 4.0);
        mas(cubren(n + 1, Caja { l: z.l + mx, t: z.t + my, r: z.r - mx, b: z.b - my }, ancho, alto), false, &mut salida);
    }
    salida
}

fn pintar(d: &Documento, k: (i32, i64, i64), ancho: f64, ancho_pt: f64, buf: &mut [u8]) {
    let escala = factor(k.0) * ancho / ancho_pt;
    let disp = [escala, 0.0, 0.0, escala, -(k.1 as f64 * LADO), -(k.2 as f64 * LADO)];
    let _ = pixpinpdf::dibujo::dibujar_con(d, 0, disp, LADO as u32, LADO as u32, buf, Some([255; 4]), None, false);
}

fn main() {
    let pdf = plano_a3();
    let d = Documento::desde_bytes(pdf.clone(), None).expect("abre");
    let t = Instant::now();
    let l = d.lista_de_dibujo(0).expect("lista");
    let (pw, ph) = d.pagina(0).unwrap().tamano();
    println!("plano A3 sintético: {} KB, {:.0}×{:.0} pt, {} órdenes, interpretar {:.0} ms", pdf.len() / 1024, pw, ph, l.ordenes.len(), t.elapsed().as_secs_f64() * 1000.0);
    // La hoja en la lista: 1080 px de ancho. Lo que se ve a 4×: 270 × 585 px de la hoja.
    let ancho = PANTALLA.0;
    let alto = ancho * ph / pw;
    let t = Instant::now();
    let _ = pixpinpdf::dibujo::dibujar_pagina(&d, 0, ancho / pw);
    println!("hoja base a 1080 px: {:.0} ms (una vez al abrir; no cambia con el nivel)", t.elapsed().as_secs_f64() * 1000.0);
    let nivel = nivel_para(ZOOM);
    let (vw, vh) = (PANTALLA.0 / ZOOM, (PANTALLA.1 / ZOOM).min(alto));
    println!("a {ZOOM}×: nivel de teselas {nivel} (×{:.2}), lo que se ve {vw:.0}×{vh:.0} px de la hoja; paseo de {FOTOGRAMAS} fotogramas (2 s) en diagonal", factor(nivel));
    println!();
    println!("| nivel | teselas al moverse | ms pintando al moverse | ms de pintar por fotograma | peor plan (ms) | teselas dibujadas por fotograma | capas | al parar: teselas / ms |");
    println!("|-------|--------------------|------------------------|----------------------------|----------------|----------------------------------|-------|------------------------|");
    let mut buf = vec![0u8; (LADO * LADO * 4.0) as usize];
    // Las cachés calientes (glifos, lista), como tras abrir y mirar un poco.
    for k in plan(nivel, Caja { l: 0.0, t: 0.0, r: vw, b: vh }, ancho, alto, 40, 0.0, false) { pintar(&d, k, ancho, pw, &mut buf); }
    for (i, nv) in NIVELES.iter().enumerate() {
        let Nivel(cada, margen, arriba, pres, bajar, capas, espera, imagen) = *nv;
        let presupuesto = ((PRESUPUESTO as f64) * pres) as usize;
        // Empieza quieto en un sitio ya pintado (lo exacto que se ve).
        let inicio = Caja { l: 120.0, t: 60.0, r: 120.0 + vw, b: 60.0 + vh };
        let mut cache: HashSet<(i32, i64, i64)> = HashSet::new();
        if !imagen { for k in plan(nivel, inicio, ancho, alto, presupuesto, margen, arriba) { cache.insert(k); } }
        // Régimen estable: lo de este nivel al moverse ya estaba (no se mide el primer cambio de nivel).
        if !imagen && bajar > 0 && nivel - bajar >= 1 {
            for k in plan(nivel - bajar, inicio, ancho, alto, presupuesto, margen, arriba) { if k.0 == nivel - bajar { cache.insert(k); } }
        }
        let (mut n_mov, mut ms_mov, mut peor) = (0usize, 0.0f64, 0.0f64);
        let mut dibujadas = 0usize;
        let mut ultimo_plan = f64::NEG_INFINITY;
        let mut z = inicio;
        for f in 0..FOTOGRAMAS {
            let ahora = f as f64 * FOTOGRAMA_MS;
            let paso = 3.0; // px de la hoja por fotograma (12 px de pantalla)
            z = Caja { l: z.l + paso, t: (z.t + paso * 0.4).min(alto - vh), r: z.r + paso, b: (z.b + paso * 0.4).min(alto) };
            if !imagen && cada != NUNCA && ahora - ultimo_plan >= cada as f64 {
                ultimo_plan = ahora;
                let n = nivel - bajar;
                if n >= 1 {
                    let t = Instant::now();
                    let mut nuevas = 0;
                    // Como `NivelesDelPdf.recortarPlan`: con teselas bastas, solo las de ese nivel.
                    for k in plan(n, z, ancho, alto, presupuesto, margen, arriba).into_iter().filter(|k| bajar == 0 || k.0 == n) {
                        if cache.insert(k) { pintar(&d, k, ancho, pw, &mut buf); nuevas += 1; }
                    }
                    let ms = t.elapsed().as_secs_f64() * 1000.0;
                    n_mov += nuevas; ms_mov += ms; peor = peor.max(ms);
                }
            }
            // Lo que se dibuja en el hilo de la pantalla: lo guardado que toca lo visto (de las capas que toquen).
            if imagen { dibujadas += 1; continue; }
            let mut por_capa: Vec<(i32, usize)> = Vec::new();
            for &(n, x, y) in cache.iter() {
                let fz = factor(n);
                let (l, t) = (x as f64 * LADO / fz, y as f64 * LADO / fz);
                let (r, b) = (l + LADO / fz, t + LADO / fz);
                if r > z.l && l < z.r && b > z.t && t < z.b {
                    match por_capa.iter_mut().find(|p| p.0 == n) { Some(p) => p.1 += 1, None => por_capa.push((n, 1)) }
                }
            }
            // Como `TeselasDelPdf.aDibujar`: de la más cercana al nivel a la más lejana, hasta la primera que tapa lo visto.
            por_capa.sort_by_key(|p| ((p.0 - nivel).abs(), -p.0));
            let mut usadas = 0;
            for p in &por_capa {
                usadas += 1;
                let f = factor(p.0);
                let necesarias = (((z.r * f / LADO).ceil() - (z.l * f / LADO).floor()) * ((z.b * f / LADO).ceil() - (z.t * f / LADO).floor())) as usize;
                if p.1 >= necesarias { break; }
            }
            dibujadas += por_capa[..usadas.min(capas)].iter().map(|p| p.1).sum::<usize>();
        }
        // Al parar: lo exacto (o la imagen).
        let t = Instant::now();
        let mut n_parar = 0;
        if imagen {
            let k = ZOOM.min((1440.0 * 3200.0 / (vw * vh * ZOOM * ZOOM)).sqrt() * ZOOM);
            let (w, h) = ((vw * k) as u32, (vh * k) as u32);
            let mut grande = vec![0u8; (w * h * 4) as usize];
            let escala = ancho / pw * k;
            let disp = [escala, 0.0, 0.0, escala, -z.l * k, -z.t * k];
            let _ = pixpinpdf::dibujo::dibujar_con(&d, 0, disp, w, h, &mut grande, Some([255; 4]), None, false);
            n_parar = 1;
        } else {
            for k in plan(nivel, z, ancho, alto, presupuesto, margen, arriba) { if cache.insert(k) { pintar(&d, k, ancho, pw, &mut buf); n_parar += 1; } }
        }
        let ms_parar = t.elapsed().as_secs_f64() * 1000.0 + espera as f64;
        println!(
            "| {i} | {n_mov} | {ms_mov:.0} | {:.1} | {peor:.0} | {:.1} | {} | {}{n_parar} / {ms_parar:.0} |",
            ms_mov / FOTOGRAMAS as f64, dibujadas as f64 / FOTOGRAMAS as f64,
            if imagen { "0".to_string() } else if capas == TODAS { "todas".to_string() } else { capas.to_string() },
            if imagen { "imagen " } else { "" }
        );
    }
}
