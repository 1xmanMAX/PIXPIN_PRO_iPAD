//! **Genera los iconos de los formatos que abre PinDesk** (6-dic-2026, el
//! dueño: «los iconos de estos formatos, que aparezcan como aparecen dentro
//! de PinDesk, el mismo formato DWG o PDF, pero en la esquinita una bolita
//! moradita»).
//!
//! Por cada extension de `pindesk_docs::formatos` pinta el logo que lleva en
//! el chat (`pindesk_ui::logo_de_tipo`: la hoja de su color con la esquina
//! doblada, su marca y su extension; la forma de
//! `pindesk_render::icono::archivo`, medida a medida) con **la bolita morada
//! de PinDesk** (`color_de_extension::PINDESK`) abajo a la derecha, en las
//! medidas de [`pindesk_ui::icono_ico::MEDIDAS`], y escribe:
//!
//! - `apps/pindesk/recursos/formatos/<ext>.ico` (van dentro de `pindesk.exe`);
//! - `apps/pindesk/formatos.rc` (`pindesk_docs::formatos::recursos_rc`);
//! - con `--muestra <png>`, una hoja con todos a 256, 32 y 16 para mirarlos.
//!
//! ```sh
//! cargo run -p pindesk-ui --example iconos_de_formatos -- [--muestra hoja.png] \
//!     [--marca <ttf negrita>] [--rotulo <ttf negrita estrecha>]
//! ```
//!
//! Sin GPU ni Windows (tiny-skia y ab_glyph, como pindesk-plantillas). Las
//! letras: Segoe UI si esta (Windows) y, si no, DejaVu Sans / Liberation
//! Sans en negrita. Los `.ico` se suben al repositorio: solo hace falta
//! volver a correrlo si cambia la lista o un logo.

use std::path::{Path, PathBuf};

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use pindesk_docs::formatos;
use pindesk_ui::{color_de_extension as ce, icono_ico, logo_de_tipo};
use tiny_skia::{
    BlendMode, Color, FillRule, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Transform,
};

/// La forma de la hoja (`pindesk_render::icono::archivo`).
const RADIO: f32 = 0.14;
const PLIEGUE: f32 = 0.3;
const ALFA_DEL_DOBLEZ: f32 = 0.38;
/// La letra oscura de los colores claros (`TINTA_OSCURA`).
const TINTA_OSCURA: u32 = ce::TINTA_OSCURA;

const MARCAS: &[&str] = &[
    r"C:\Windows\Fonts\segoeuib.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
];
const ROTULOS: &[&str] = &[
    r"C:\Windows\Fonts\seguisb.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
];
/// La de reserva de los simbolos (♪ ★ ✎ €), si la de la marca no los tiene.
const SIMBOLOS: &[&str] = &[
    r"C:\Windows\Fonts\seguisym.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
];

struct Letras {
    marca: FontVec,
    rotulo: FontVec,
    simbolos: FontVec,
}

fn cargar(pedida: Option<&Path>, lista: &[&str]) -> FontVec {
    let candidatas: Vec<PathBuf> = pedida
        .map(Path::to_path_buf)
        .into_iter()
        .chain(lista.iter().map(PathBuf::from))
        .collect();
    for c in &candidatas {
        if let Ok(b) = std::fs::read(c)
            && let Ok(f) = FontVec::try_from_vec(b)
        {
            eprintln!("letra: {}", c.display());
            return f;
        }
    }
    panic!("no hay ninguna letra de {candidatas:?}: pasala con --marca / --rotulo");
}

fn color(rgb: u32, a: f32) -> Color {
    let c = |d: u32| ((rgb >> d) & 0xFF) as f32 / 255.0;
    Color::from_rgba(c(16), c(8), c(0), a).unwrap_or(Color::BLACK)
}

/// El contorno de la hoja en `(x, y, lado)`, con curvas de verdad.
fn hoja(x: f32, y: f32, w: f32) -> tiny_skia::Path {
    let (h, r, p) = (w, w * RADIO, w * PLIEGUE);
    let mut b = PathBuilder::new();
    b.move_to(x + r, y);
    b.line_to(x + w - p, y);
    b.line_to(x + w, y + p);
    b.line_to(x + w, y + h - r);
    b.quad_to(x + w, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.quad_to(x, y + h, x, y + h - r);
    b.line_to(x, y + r);
    b.quad_to(x, y, x + r, y);
    b.close();
    b.finish().expect("hoja")
}

fn doblez(x: f32, y: f32, w: f32) -> tiny_skia::Path {
    let (r, p) = (w * RADIO, w * PLIEGUE);
    let mut b = PathBuilder::new();
    b.move_to(x + w - p, y);
    b.line_to(x + w - p, y + p - r * 0.6);
    b.quad_to(x + w - p, y + p, x + w - p + r * 0.6, y + p);
    b.line_to(x + w, y + p);
    b.close();
    b.finish().expect("doblez")
}

/// La letra que tiene todos los caracteres de `t` (la pedida o la de los
/// simbolos).
fn letra_para<'a>(pedida: &'a FontVec, reserva: &'a FontVec, t: &str) -> &'a FontVec {
    if t.chars().all(|c| pedida.glyph_id(c).0 != 0) {
        pedida
    } else {
        reserva
    }
}

/// **Pinta `t` centrado por su tinta en `(cx, cy)`** con `tam` px de alto de
/// letra, sin pasar de `ancho_max`.
#[allow(clippy::too_many_arguments)]
fn texto(
    pm: &mut Pixmap,
    f: &FontVec,
    t: &str,
    tam: f32,
    cx: f32,
    cy: f32,
    ancho_max: f32,
    rgb: u32,
    alfa: f32,
) {
    let colocar = |tam: f32| {
        let s = f.as_scaled(PxScale::from(tam));
        let mut x = 0.0;
        let mut v = Vec::new();
        let mut antes = None;
        for c in t.chars() {
            let id = f.glyph_id(c);
            if let Some(a) = antes {
                x += s.kern(a, id);
            }
            v.push(id.with_scale_and_position(tam, point(x, s.ascent())));
            x += s.h_advance(id);
            antes = Some(id);
        }
        let contornos: Vec<_> = v.into_iter().filter_map(|g| f.outline_glyph(g)).collect();
        let mut caja: Option<ab_glyph::Rect> = None;
        for o in &contornos {
            let b = o.px_bounds();
            caja = Some(match caja {
                None => b,
                Some(c) => ab_glyph::Rect {
                    min: point(c.min.x.min(b.min.x), c.min.y.min(b.min.y)),
                    max: point(c.max.x.max(b.max.x), c.max.y.max(b.max.y)),
                },
            });
        }
        (contornos, caja)
    };
    let (mut contornos, mut caja) = colocar(tam);
    if let Some(c) = caja
        && c.width() > ancho_max
    {
        (contornos, caja) = colocar(tam * ancho_max / c.width());
    }
    let Some(caja) = caja else { return };
    // Al pixel entero: a 16 px una letra a medio pixel sale borrosa.
    let dx = (cx - (caja.min.x + caja.max.x) / 2.0).round();
    let dy = (cy - (caja.min.y + caja.max.y) / 2.0).round();
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let c = color(rgb, 1.0);
    for o in &contornos {
        let b = o.px_bounds();
        let pixeles = pm.pixels_mut();
        o.draw(|gx, gy, cob| {
            let x = b.min.x as i32 + gx as i32 + dx as i32;
            let y = b.min.y as i32 + gy as i32 + dy as i32;
            if x < 0 || y < 0 || x >= w || y >= h {
                return;
            }
            let a = (cob.clamp(0.0, 1.0) * alfa).clamp(0.0, 1.0);
            let i = (y * w + x) as usize;
            pixeles[i] = encima(pixeles[i], c, a);
        });
    }
}

/// `c` con alfa `a` encima de un pixel premultiplicado.
fn encima(d: PremultipliedColorU8, c: Color, a: f32) -> PremultipliedColorU8 {
    let m = |s: f32, d: u8| {
        (s * a * 255.0 + d as f32 * (1.0 - a))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    let alfa = (a * 255.0 + d.alpha() as f32 * (1.0 - a))
        .round()
        .clamp(0.0, 255.0) as u8;
    let (r, g, b) = (
        m(c.red(), d.red()),
        m(c.green(), d.green()),
        m(c.blue(), d.blue()),
    );
    PremultipliedColorU8::from_rgba(r.min(alfa), g.min(alfa), b.min(alfa), alfa)
        .unwrap_or(PremultipliedColorU8::TRANSPARENT)
}

/// La bolita: su diametro para un icono de `lado`.
fn diametro_de_la_bolita(lado: f32) -> f32 {
    if lado <= 20.0 {
        (lado * 0.4).round().max(6.0)
    } else if lado <= 32.0 {
        (lado * 0.36).round()
    } else if lado <= 48.0 {
        (lado * 0.32).round()
    } else {
        lado * 0.26
    }
}

/// Hasta que lado se pinta en «pequeno»: la marca o la extension solas y
/// grandes (la extension de debajo de la marca no se lee).
const PEQUENO: u32 = 32;

/// **Un icono de `lado` px** para la extension `ext`.
fn pintar(letras: &Letras, ext: &str, lado: u32) -> Pixmap {
    let mut pm = Pixmap::new(lado, lado).expect("pixmap");
    let s = lado as f32;
    let logo = logo_de_tipo::de(&format!("x.{ext}"));
    let tinta = if logo.texto_oscuro {
        TINTA_OSCURA
    } else {
        0xFFFFFF
    };
    // La hoja arriba a la izquierda, con un poco de aire (que el borde
    // suavizado no se corte), y la esquina de abajo a la derecha para la
    // bolita, que asi no tapa la extension.
    let aire = (s * 0.03).max(0.5);
    let w = (s * 0.86).round();
    let (x, y) = (aire, aire);
    let mut p = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    p.set_color(color(logo.color, 1.0));
    pm.fill_path(
        &hoja(x, y, w),
        &p,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    p.set_color(Color::from_rgba(1.0, 1.0, 1.0, ALFA_DEL_DOBLEZ).unwrap_or(Color::WHITE));
    pm.fill_path(
        &doblez(x, y, w),
        &p,
        FillRule::Winding,
        Transform::identity(),
        None,
    );

    let rotulo = logo.rotulo.to_uppercase();
    let largo = rotulo.chars().count();
    let pequeno = lado <= PEQUENO;
    let cx = x + w / 2.0;
    match logo.marca.filter(|m| !m.is_empty()) {
        Some(marca) => {
            let f = letra_para(&letras.marca, &letras.simbolos, marca);
            let n = marca.chars().count();
            if pequeno {
                let tam = w * [0.66, 0.66, 0.5, 0.4][n.min(3)];
                texto(
                    &mut pm,
                    f,
                    marca,
                    tam,
                    x + w * 0.44,
                    y + w * 0.54,
                    w * 0.8,
                    tinta,
                    1.0,
                );
            } else {
                let tam = w * [0.44, 0.44, 0.34, 0.27][n.min(3)];
                texto(
                    &mut pm,
                    f,
                    marca,
                    tam,
                    cx,
                    y + w * 0.47,
                    w * 0.7,
                    tinta,
                    1.0,
                );
                let tam = if largo <= 3 { 0.19 } else { 0.165 } * w;
                let f = letra_para(&letras.rotulo, &letras.simbolos, &rotulo);
                texto(
                    &mut pm,
                    f,
                    &rotulo,
                    tam,
                    cx,
                    y + w * 0.8,
                    w * 0.62,
                    tinta,
                    0.92,
                );
            }
        }
        None => {
            let f = letra_para(&letras.rotulo, &letras.simbolos, &rotulo);
            if pequeno {
                // Lo mas grande que quepa, arriba de la bolita.
                let tam = w * if largo <= 3 { 0.46 } else { 0.38 };
                texto(
                    &mut pm,
                    f,
                    &rotulo,
                    tam,
                    x + w * 0.47,
                    y + w * 0.47,
                    w * 0.92,
                    tinta,
                    1.0,
                );
            } else {
                let tam = if largo <= 3 { 0.3 } else { 0.25 } * w;
                texto(
                    &mut pm,
                    f,
                    &rotulo,
                    tam,
                    cx,
                    y + w * 0.58,
                    w * 0.84,
                    tinta,
                    1.0,
                );
            }
        }
    }

    // La bolita morada de PinDesk, abajo a la derecha, con un hueco
    // transparente alrededor: se distingue sobre cualquier fondo y sobre el
    // color de la hoja.
    let d = diametro_de_la_bolita(s);
    let hueco = (s / 24.0).max(1.0);
    let (bx, by) = (s - d / 2.0, s - d / 2.0);
    let mut limpiar = Paint {
        anti_alias: true,
        blend_mode: BlendMode::Clear,
        ..Paint::default()
    };
    limpiar.set_color(Color::BLACK);
    if let Some(c) = PathBuilder::from_circle(bx, by, d / 2.0 + hueco) {
        pm.fill_path(&c, &limpiar, FillRule::Winding, Transform::identity(), None);
    }
    p.set_color(color(ce::PINDESK.color, 1.0));
    if let Some(c) = PathBuilder::from_circle(bx, by, d / 2.0) {
        pm.fill_path(&c, &p, FillRule::Winding, Transform::identity(), None);
    }
    // Un brillo suave arriba a la izquierda de la bolita (de 32 px en
    // adelante), como el logo de PinDesk.
    if lado >= 32 {
        p.set_color(Color::from_rgba(1.0, 1.0, 1.0, 0.28).unwrap_or(Color::WHITE));
        if let Some(c) = PathBuilder::from_circle(bx - d * 0.14, by - d * 0.14, d * 0.22) {
            pm.fill_path(&c, &p, FillRule::Winding, Transform::identity(), None);
        }
    }
    pm
}

/// Copia `src` en `dst` en `(x, y)`, agrandada `veces` sin suavizar.
fn pegar(dst: &mut Pixmap, src: &Pixmap, x: i32, y: i32, veces: u32) {
    let v = veces as f32;
    let p = tiny_skia::PixmapPaint {
        quality: tiny_skia::FilterQuality::Nearest,
        ..tiny_skia::PixmapPaint::default()
    };
    dst.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &p,
        Transform::from_row(v, 0.0, 0.0, v, x as f32, y as f32),
        None,
    );
}

fn rellenar(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, rgb: u32) {
    if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w, h) {
        let mut p = Paint::default();
        p.set_color(color(rgb, 1.0));
        pm.fill_rect(r, &p, Transform::identity(), None);
    }
}

/// La hoja de muestra: cada formato a 256, y a 32 y 16 (tal cual y al
/// cuadruple, para ver los pixeles) sobre claro y sobre oscuro.
fn muestra(letras: &Letras, destino: &Path) {
    let exts: Vec<&str> = formatos::todas().map(|(_, e)| e).collect();
    let (cw, ch) = (420u32, 300u32);
    let columnas = 8u32;
    let filas = (exts.len() as u32).div_ceil(columnas);
    let mut hoja = Pixmap::new(cw * columnas, ch * filas).expect("muestra");
    hoja.fill(Color::from_rgba8(0xF3, 0xF3, 0xF3, 0xFF));
    for (k, ext) in exts.iter().enumerate() {
        let (c, f) = (k as u32 % columnas, k as u32 / columnas);
        let (x0, y0) = ((c * cw) as i32, (f * ch) as i32);
        pegar(&mut hoja, &pintar(letras, ext, 256), x0 + 8, y0 + 8, 1);
        // A la derecha: claro arriba, oscuro abajo.
        let xd = x0 + 276;
        rellenar(
            &mut hoja,
            xd as f32 - 6.0,
            y0 as f32 + 8.0,
            140.0,
            124.0,
            0xFFFFFF,
        );
        rellenar(
            &mut hoja,
            xd as f32 - 6.0,
            y0 as f32 + 140.0,
            140.0,
            124.0,
            0x202020,
        );
        for (dy, _) in [(8, 0), (140, 1)] {
            let y = y0 + dy + 6;
            pegar(&mut hoja, &pintar(letras, ext, 32), xd, y, 1);
            pegar(&mut hoja, &pintar(letras, ext, 16), xd + 40, y + 8, 1);
            pegar(&mut hoja, &pintar(letras, ext, 24), xd + 62, y + 4, 1);
            pegar(&mut hoja, &pintar(letras, ext, 16), xd, y + 44, 4);
            pegar(&mut hoja, &pintar(letras, ext, 32), xd + 68, y + 44, 2);
        }
        texto(
            &mut hoja,
            &letras.rotulo,
            &format!(".{ext}  {}", formatos::progid(ext)),
            16.0,
            x0 as f32 + 136.0,
            y0 as f32 + 284.0,
            400.0,
            0x333333,
            1.0,
        );
    }
    hoja.save_png(destino).expect("guardar la muestra");
    eprintln!("muestra: {}", destino.display());
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut hoja, mut marca, mut rotulo) = (None, None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--muestra" => hoja = args.next().map(PathBuf::from),
            "--marca" => marca = args.next().map(PathBuf::from),
            "--rotulo" => rotulo = args.next().map(PathBuf::from),
            otro => panic!("no se entiende {otro}"),
        }
    }
    let letras = Letras {
        marca: cargar(marca.as_deref(), MARCAS),
        rotulo: cargar(rotulo.as_deref(), ROTULOS),
        simbolos: cargar(None, SIMBOLOS),
    };
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/pindesk");
    let carpeta = app.join("recursos/formatos");
    std::fs::create_dir_all(&carpeta).expect("carpeta de los iconos");
    let mut total = 0;
    for (_, ext) in formatos::todas() {
        let imagenes: Vec<(u32, Vec<u8>)> = icono_ico::MEDIDAS
            .iter()
            .map(|&l| (l, pintar(&letras, ext, l).encode_png().expect("png")))
            .collect();
        let ico = icono_ico::empaquetar(&imagenes);
        assert!(icono_ico::indice(&ico).is_some());
        total += ico.len();
        std::fs::write(carpeta.join(formatos::fichero_del_icono(ext)), ico).expect("escribir");
    }
    std::fs::write(app.join("formatos.rc"), formatos::recursos_rc()).expect("formatos.rc");
    eprintln!(
        "{} iconos, {} KB en total",
        formatos::todas().count(),
        total / 1024
    );
    if let Some(h) = hoja {
        muestra(&letras, &h);
    }
}
