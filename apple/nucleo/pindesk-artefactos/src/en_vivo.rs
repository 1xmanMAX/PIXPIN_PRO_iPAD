//! **La prueba en vivo** (puerto de `asistente/EnVivo.kt` de Android
//! v0.180.0): lo que crea el asistente se abre de verdad, sin pantalla, antes
//! de darselo al usuario. Una miniapp se carga en un navegador del tamano de
//! un telefono ([`ANCHO_CSS`] × [`ALTO_CSS`] px de CSS): se recogen sus
//! errores de JavaScript ([`ESPIA`]) y se le saca una **foto**; de un PDF se
//! pinta la primera hoja; de un grafico, la imagen; de un plano, su dibujo
//! ([`svg_del_plano`], que en Windows abre el mismo navegador). La foto va al
//! modelo con el resultado de su herramienta, asi **ve** lo que hizo
//! (cortado, vacio, montado) y lo arregla.
//!
//! Aqui, lo que no depende del navegador: que se prueba, el guion que
//! atrapa los errores y lo que se le cuenta al modelo.

use crate::dxf::{self, Entidad, Plano, Punto};

/// El ancho de la pantalla de prueba, en px de CSS (un telefono).
pub const ANCHO_CSS: u32 = 390;
/// Su alto.
pub const ALTO_CSS: u32 = 844;
/// Cuanto se espera, ya cargada, a que pinte lo que pinta al empezar (ms).
pub const ESPERA_MS: u64 = 1_800;
/// Los errores que se cuentan, como mucho.
pub const MAX_ERRORES: usize = 8;
/// El lado mas largo de la foto que va al modelo (px): lo que necesita para
/// mirarla sin gastar de mas.
pub const LADO_FOTO: u32 = 1_000;
/// La calidad JPEG de la foto.
pub const CALIDAD_FOTO: u8 = 80;

/// Lo que precede a cada error en los mensajes del [`ESPIA`].
pub const MARCA: &str = "pindesk-error:";

/// **El guion que atrapa los errores** de la pagina: se mete antes de que
/// cargue (`AddScriptToExecuteOnDocumentCreated`) y manda cada error de
/// JavaScript, cada promesa sin atrapar, cada recurso que no carga y cada
/// `console.error` por `chrome.webview.postMessage`, con [`MARCA`] delante.
pub const ESPIA: &str = r#"(() => {
  let n = 0;
  const mandar = (t) => { if (n >= 8) return; n++; try { window.chrome.webview.postMessage("pindesk-error:" + String(t).slice(0, 220)); } catch (e) {} };
  window.addEventListener("error", (e) => {
    if (e && e.target && e.target !== window && (e.target.src || e.target.href)) mandar("no cargó " + (e.target.src || e.target.href));
    else mandar("línea " + (e.lineno || 0) + ": " + (e.message || "error"));
  }, true);
  window.addEventListener("unhandledrejection", (e) => mandar("promesa sin atrapar: " + (e.reason && e.reason.message ? e.reason.message : e.reason)));
  const original = console.error;
  console.error = function (...a) { mandar(a.map((x) => (x && x.message) ? x.message : String(x)).join(" ")); return original.apply(this, a); };
})();"#;

/// Lo que dice un mensaje del [`ESPIA`], si es suyo.
pub fn error_de_mensaje(m: &str) -> Option<String> {
    m.strip_prefix(MARCA)
        .map(|e| e.trim().chars().take(220).collect())
}

/// **La pagina que se prueba** de un archivo creado: la miniapp tal cual, o
/// el SVG en una pagina en blanco. `None`: no es algo que se vea.
pub fn pagina_de(nombre: &str, texto: &str) -> Option<String> {
    match crate::extension(nombre).as_str() {
        "html" | "htm" => Some(texto.to_string()),
        "svg" => Some(format!(
            "<!doctype html><meta name=viewport content='width=device-width'><body style='margin:0;background:#fff'>{texto}"
        )),
        _ => None,
    }
}

/// **Lo que se le cuenta al modelo** de la prueba de una miniapp (va detras
/// de la revision del archivo).
pub fn para_el_modelo(errores: &[String], captura: bool) -> String {
    let foto = if captura {
        " Va adjunta una captura de como se ve en un telefono: revisala."
    } else {
        ""
    };
    if errores.is_empty() {
        format!("\nAl abrirla: sin errores de JavaScript.{foto}")
    } else {
        format!(
            "\nAl abrirla hubo errores de JavaScript (arreglalos):\n{}{foto}",
            errores
                .iter()
                .map(|e| format!("- {e}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    }
}

/// El tamano de la foto para el modelo: el lado largo a [`LADO_FOTO`] como
/// mucho, sin agrandarla.
pub fn tamano_foto(ancho: u32, alto: u32) -> (u32, u32) {
    let lado = ancho.max(alto).max(1);
    if lado <= LADO_FOTO {
        return (ancho.max(1), alto.max(1));
    }
    let e = LADO_FOTO as f64 / lado as f64;
    (
        ((ancho as f64 * e).round() as u32).max(1),
        ((alto as f64 * e).round() as u32).max(1),
    )
}

// ---------------------------------------------------------------------------
// El plano, dibujado

/// El color de AutoCAD en papel blanco (el 7, negro; el 2, amarillo oscuro
/// para que se lea).
fn color(aci: u8) -> &'static str {
    match aci {
        1 => "#d32f2f",
        2 => "#b8860b",
        3 => "#2e7d32",
        4 => "#00838f",
        5 => "#1565c0",
        6 => "#ad1457",
        8 | 9 => "#808080",
        _ => "#1e1e24",
    }
}

fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn escapar(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// **Un paso de rejilla redondo** (1, 2 o 5 por una potencia de 10) para
/// unas 6-15 rayas en el lado largo (Android `VistaDelPlano.pasoRedondo`).
pub fn paso_redondo(largo: f64) -> f64 {
    if !largo.is_finite() || largo <= 0.0 {
        return 1.0;
    }
    let crudo = largo / 10.0;
    let e = 10f64.powf(crudo.log10().floor());
    let m = crudo / e;
    e * if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    }
}

/// El paso de la rejilla de medida de un plano.
pub fn paso_de_la_rejilla(p: &Plano) -> f64 {
    let l = dxf::limites(p);
    paso_redondo((l[2] - l[0]).max(l[3] - l[1]))
}

/// «1», «0.5», «200»: el paso sin ceros de mas.
pub fn paso_escrito(paso: f64) -> String {
    n(paso)
}

/// **Lo que se le dice al modelo con la captura del plano** (12-nov-2026,
/// Android v0.206 `VistaDelPlano.leyenda`): la rejilla y que revisar.
pub fn leyenda_del_plano(p: &Plano) -> String {
    format!(
        "Va adjunta una captura del plano (la rejilla gris es de {} {}, con su medida en los bordes): revisala con ojo critico \
(muros que no cierran, puertas que no abren a ningun ambiente, ambientes que se pisan o no cuadran con sus cotas, textos fuera \
de su ambiente) y, si algo falla, vuelve a mandar el plano entero corregido.",
        paso_escrito(paso_de_la_rejilla(p)),
        p.unidades
    )
}

/// **El plano en SVG**, en una pagina para la prueba en vivo: Y hacia
/// arriba, cada capa con su color, las cotas con sus marcas y su medida, como
/// las escribe el DXF ([`dxf::escribir`]). Debajo, **una rejilla de medida**
/// redonda con sus valores en los bordes (12-nov-2026, Android v0.206): lo
/// que hace un arquitecto al imprimir una prueba, para que el modelo vea a
/// ojo si lo dibujado mide lo que dice.
pub fn svg_del_plano(p: &Plano) -> String {
    let lim = dxf::limites(p);
    let (ancho, alto) = ((lim[2] - lim[0]).max(1e-6), (lim[3] - lim[1]).max(1e-6));
    let diag = ancho.hypot(alto);
    let letra = diag / 80.0;
    let margen = diag / 20.0;
    let color_de = |capa: &str| {
        color(
            p.capas
                .iter()
                .find(|c| c.nombre == capa)
                .map_or(7, |c| c.color),
        )
    };
    let mut s = String::new();
    let linea = |s: &mut String, c: &str, a: Punto, b: Punto| {
        s.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{c}\"/>",
            n(a.0),
            n(a.1),
            n(b.0),
            n(b.1)
        ));
    };
    let texto = |s: &mut String, c: &str, en: Punto, t: &str, h: f64, ang: f64, centrado: bool| {
        s.push_str(&format!(
            "<text transform=\"translate({} {}) scale(1 -1) rotate({})\" font-size=\"{}\" fill=\"{c}\" stroke=\"none\"{}>{}</text>",
            n(en.0),
            n(en.1),
            n(-ang),
            n(h),
            if centrado {
                " text-anchor=\"middle\""
            } else {
                ""
            },
            escapar(t)
        ));
    };
    // La rejilla, gris y debajo de todo, con su medida en los bordes.
    let paso = paso_redondo(ancho.max(alto));
    let gris = "#e3e3e3";
    let rotulo = "#9e9e9e";
    let mut x = (lim[0] / paso).floor() * paso;
    while x <= lim[2] + 1e-9 {
        linea(&mut s, gris, (x, lim[1]), (x, lim[3]));
        texto(
            &mut s,
            rotulo,
            (x, lim[1] - margen * 0.6),
            &dxf::medida(x, &p.unidades),
            letra * 0.9,
            0.0,
            true,
        );
        x += paso;
    }
    let mut y = (lim[1] / paso).floor() * paso;
    while y <= lim[3] + 1e-9 {
        linea(&mut s, gris, (lim[0], y), (lim[2], y));
        texto(
            &mut s,
            rotulo,
            (lim[0] - margen * 0.5, y),
            &dxf::medida(y, &p.unidades),
            letra * 0.9,
            0.0,
            true,
        );
        y += paso;
    }
    for e in &p.entidades {
        let c = color_de(e.capa());
        match e {
            Entidad::Polilinea {
                puntos, cerrada, ..
            } => {
                let pts = puntos
                    .iter()
                    .map(|q| format!("{},{}", n(q.0), n(q.1)))
                    .collect::<Vec<_>>()
                    .join(" ");
                let etiqueta = if *cerrada { "polygon" } else { "polyline" };
                s.push_str(&format!("<{etiqueta} points=\"{pts}\" stroke=\"{c}\"/>"));
            }
            Entidad::Circulo { centro, radio, .. } => s.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" stroke=\"{c}\"/>",
                n(centro.0),
                n(centro.1),
                n(*radio)
            )),
            Entidad::Arco {
                centro,
                radio,
                desde,
                hasta,
                ..
            } => {
                let (d, h) = (desde.to_radians(), hasta.to_radians());
                let barrido = (hasta - desde).rem_euclid(360.0);
                let ini = (centro.0 + radio * d.cos(), centro.1 + radio * d.sin());
                let fin = (centro.0 + radio * h.cos(), centro.1 + radio * h.sin());
                s.push_str(&format!(
                    "<path d=\"M {} {} A {r} {r} 0 {} 1 {} {}\" stroke=\"{c}\"/>",
                    n(ini.0),
                    n(ini.1),
                    u8::from(barrido > 180.0),
                    n(fin.0),
                    n(fin.1),
                    r = n(*radio)
                ));
            }
            Entidad::Texto {
                en,
                texto: t,
                altura,
                ..
            } => {
                let h = if *altura > 0.0 { *altura } else { letra };
                texto(&mut s, c, *en, t, h, 0.0, false);
            }
            Entidad::Cota {
                a,
                b,
                texto: t,
                altura,
                separacion,
                ..
            } => {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let largo = dx.hypot(dy);
                if largo <= 0.0 {
                    continue;
                }
                let (ux, uy) = (dx / largo, dy / largo);
                let (nx, ny) = (-uy, ux);
                let h = if *altura > 0.0 { *altura } else { letra };
                let sep = if *separacion != 0.0 {
                    *separacion
                } else {
                    h * 2.0
                };
                let a2 = (a.0 + nx * sep, a.1 + ny * sep);
                let b2 = (b.0 + nx * sep, b.1 + ny * sep);
                let r = sep + h / 2.0;
                linea(&mut s, c, *a, (a.0 + nx * r, a.1 + ny * r));
                linea(&mut s, c, *b, (b.0 + nx * r, b.1 + ny * r));
                linea(&mut s, c, a2, b2);
                let m = h / 2.0 / 1.4;
                for q in [a2, b2] {
                    linea(
                        &mut s,
                        c,
                        (q.0 - (ux + nx) * m, q.1 - (uy + ny) * m),
                        (q.0 + (ux + nx) * m, q.1 + (uy + ny) * m),
                    );
                }
                let mut ang = dy.atan2(dx).to_degrees();
                if !(-90.0..=90.0).contains(&ang) {
                    ang += 180.0;
                }
                let medio = (
                    (a2.0 + b2.0) / 2.0 + nx * h * 0.7,
                    (a2.1 + b2.1) / 2.0 + ny * h * 0.7,
                );
                let dicho = if t.trim().is_empty() {
                    dxf::medida(largo, &p.unidades)
                } else {
                    t.clone()
                };
                texto(&mut s, c, medio, &dicho, h, ang, true);
            }
        }
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
<style>html,body{{margin:0;height:100%;background:#fff}}svg{{display:block;width:100%;height:100%}}svg *{{vector-effect:non-scaling-stroke}}</style></head><body>\
<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" preserveAspectRatio=\"xMidYMid meet\">\
<g transform=\"scale(1 -1)\" fill=\"none\" stroke-width=\"1.2\" font-family=\"Segoe UI, Arial, sans-serif\">{s}</g></svg></body></html>",
        n(lim[0] - margen),
        n(-(lim[3] + margen)),
        n(ancho + 2.0 * margen),
        n(alto + 2.0 * margen),
    )
}

/// El tamano de la pantalla para fotografiar un plano: apaisada si el plano
/// lo es (el lado largo, 1000 px de CSS).
pub fn pantalla_del_plano(p: &Plano) -> (u32, u32) {
    let l = dxf::limites(p);
    let (a, h) = ((l[2] - l[0]).max(1e-6), (l[3] - l[1]).max(1e-6));
    if a >= h {
        (1000, ((1000.0 * h / a).round() as u32).clamp(300, 1000))
    } else {
        (((1000.0 * a / h).round() as u32).clamp(300, 1000), 1000)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn que_se_prueba_y_lo_que_se_cuenta() {
        assert!(pagina_de("a.html", "<p>x").is_some());
        assert!(pagina_de("a.HTM", "<p>x").is_some());
        assert!(pagina_de("a.svg", "<svg/>").unwrap().contains("<svg/>"));
        assert!(pagina_de("a.md", "# x").is_none());
        assert_eq!(
            para_el_modelo(&[], true),
            "\nAl abrirla: sin errores de JavaScript. Va adjunta una captura de como se ve en un telefono: revisala."
        );
        let mal = para_el_modelo(&["línea 3: x is not defined".into()], false);
        assert!(
            mal.contains("arreglalos):\n- línea 3: x is not defined"),
            "{mal}"
        );
        assert_eq!(
            error_de_mensaje("pindesk-error:línea 1: boom").as_deref(),
            Some("línea 1: boom")
        );
        assert_eq!(error_de_mensaje("otra cosa"), None);
        assert!(ESPIA.contains(MARCA));
    }

    #[test]
    fn el_paso_de_la_rejilla_es_redondo() {
        assert_eq!(paso_redondo(10.0), 1.0);
        assert_eq!(paso_redondo(25.0), 2.0);
        assert_eq!(paso_redondo(60.0), 5.0);
        assert_eq!(paso_redondo(8000.0), 1000.0);
        assert_eq!(paso_redondo(0.0), 1.0);
        assert_eq!(paso_escrito(0.5), "0.5");
        assert_eq!(paso_escrito(200.0), "200");
    }

    #[test]
    fn la_foto_no_pasa_de_mil() {
        assert_eq!(tamano_foto(780, 1688), (462, 1000));
        assert_eq!(tamano_foto(500, 300), (500, 300));
        assert_eq!(tamano_foto(4000, 1000), (1000, 250));
    }

    #[test]
    fn el_plano_se_dibuja_en_svg() {
        let a = match serde_json::json!({
            "nombre": "casa", "unidades": "m",
            "capas": [{"nombre": "MUROS", "color": 1}],
            "entidades": [
                {"tipo": "rectangulo", "capa": "MUROS", "esquina": [0, 0], "tam": [8, 10]},
                {"tipo": "arco", "capa": "PUERTAS", "centro": [1, 0], "radio": 0.9, "desde": 0, "hasta": 90},
                {"tipo": "circulo", "centro": [4, 5], "radio": 0.3},
                {"tipo": "texto", "en": [2, 2], "texto": "Sala <1>"},
                {"tipo": "cota", "capa": "COTAS", "puntos": [[0, 0], [8, 0]]}
            ]
        }) {
            serde_json::Value::Object(o) => o,
            _ => unreachable!(),
        };
        let p = dxf::validar(&a).unwrap();
        let h = svg_del_plano(&p);
        assert!(h.contains("<polygon") && h.contains("#d32f2f"), "{h}");
        assert!(h.contains("A 0.9 0.9 0 0 1"), "{h}");
        assert!(h.contains("<circle"), "{h}");
        assert!(h.contains("Sala &lt;1&gt;"), "{h}");
        assert!(h.contains(">8.00</text>"), "la medida de la cota: {h}");
        assert!(h.contains("scale(1 -1)"), "Y hacia arriba");
        // La rejilla de medida: de 1 m en un plano de 8 x 10 m (mas la cota).
        assert_eq!(paso_de_la_rejilla(&p), 1.0);
        assert!(h.contains("#e3e3e3") && h.contains(">10.00</text>"), "{h}");
        assert!(leyenda_del_plano(&p).contains("rejilla gris es de 1 m"));
        let (a, h) = pantalla_del_plano(&p);
        assert!(h == 1000 && (700..900).contains(&a), "{a}x{h}: de pie");
    }
}
