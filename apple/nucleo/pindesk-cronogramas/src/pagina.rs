//! **Las paginas**: el cronograma (resumen, tabla con la EDT sangrada y la
//! Gantt en barras, con lo critico en rojo, los hitos en rombo y el avance
//! dentro de cada barra) y el presupuesto (el total, cada capitulo con su
//! barra y el arbol de partidas con su medicion y sus recursos, que se
//! despliegan con `<details>`). Sin JavaScript, como en Android
//! (`CronogramaDeObra.html` y `Presupuesto.html`): las abre el visor de
//! paginas, con su riel, el dia/noche (`prefers-color-scheme`) y exportar.
//!
//! Los rotulos los pone quien llama ([`Textos`]): en la app, el catalogo de
//! idiomas; las claves estan en [`CLAVES`].

use crate::cronograma::{Proyecto, Relacion, Tarea};
use crate::fecha::Fecha;
use crate::presupuesto::{Nodo, Presupuesto};

/// Los rotulos de las paginas, por clave (las de [`CLAVES`]).
pub trait Textos {
    /// El texto de `clave`.
    fn t(&self, clave: &str) -> String;
    /// El texto de `clave` con `{ $variable }` puesto a `valor`.
    fn con(&self, clave: &str, variable: &str, valor: &str) -> String;
    /// La etiqueta del idioma para `<html lang>`.
    fn etiqueta(&self) -> String {
        "es".into()
    }
}

/// Todas las claves que usan las paginas y los avisos (todas en los catalogos
/// de `pindesk-store`; lo comprueba una prueba).
pub const CLAVES: &[&str] = &[
    "obra-actividades",
    "obra-inicio",
    "obra-fin",
    "obra-dias",
    "obra-plazo",
    "obra-avance-fisico",
    "obra-criticas",
    "obra-col-codigo",
    "obra-col-actividad",
    "obra-col-dias",
    "obra-col-predecesoras",
    "obra-rel-cc",
    "obra-rel-ff",
    "obra-rel-cf",
    "obra-ley-avance",
    "obra-ley-critica",
    "obra-ley-resumen",
    "obra-ley-hito",
    "obra-meses",
    "obra-presupuesto",
    "obra-certificacion",
    "obra-hecho-con",
    "obra-partidas",
    "obra-total",
    "obra-valorizado",
    "obra-col-item",
    "obra-col-descripcion",
    "obra-col-unidad",
    "obra-col-metrado",
    "obra-col-precio-unitario",
    "obra-col-parcial",
    "obra-medicion",
    "obra-med-unidades",
    "obra-med-largo",
    "obra-med-ancho",
    "obra-med-alto",
    "obra-recurso",
    "obra-cantidad",
    "obra-precio",
    "obra-error-titulo",
    "obra-error-leer",
    "obra-error-xer-sin-tareas",
    "obra-error-xml-ilegible",
    "obra-error-xml-sin-tareas",
    "obra-error-mpp",
    "obra-error-bc3-sin-raiz",
];

/// Para meter un texto en HTML (tambien en un atributo).
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `v` con `dec` decimales y los miles separados por `sep` (el `%,.Nf` de
/// Android con `Locale.ROOT`).
pub fn agrupado(v: f64, dec: usize, sep: &str) -> String {
    let s = format!("{:.*}", dec, v.abs());
    let (entera, decimales) = match s.split_once('.') {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (s, None),
    };
    let mut con = String::new();
    for (i, c) in entera.chars().enumerate() {
        if i > 0 && (entera.len() - i) % 3 == 0 {
            con.push_str(sep);
        }
        con.push(c);
    }
    let signo = if v < 0.0 && s_no_es_cero(&con, decimales.as_deref()) {
        "-"
    } else {
        ""
    };
    match decimales {
        Some(d) => format!("{signo}{con}.{d}"),
        None => format!("{signo}{con}"),
    }
}

fn s_no_es_cero(entera: &str, dec: Option<&str>) -> bool {
    entera
        .chars()
        .chain(dec.unwrap_or("").chars())
        .any(|c| ('1'..='9').contains(&c))
}

fn f3(x: f64) -> String {
    format!("{x:.3}")
}

fn corta(f: Option<Fecha>) -> String {
    f.map(|f| f.corta()).unwrap_or_default()
}

/// Un numero del cronograma: miles con espacio.
fn num(v: Option<f64>, dec: usize) -> String {
    v.map(|v| agrupado(v, dec, " ")).unwrap_or_default()
}

/// Las predecesoras como se leen: «A1000, A1010 CC» (la fin-comienzo no se
/// escribe).
pub fn predecesoras(tarea: &Tarea, t: &dyn Textos) -> String {
    tarea
        .predecesoras
        .iter()
        .map(|p| {
            let rel = match p.relacion {
                Some(Relacion::ComienzoComienzo) => Some("obra-rel-cc"),
                Some(Relacion::FinFin) => Some("obra-rel-ff"),
                Some(Relacion::ComienzoFin) => Some("obra-rel-cf"),
                Some(Relacion::FinComienzo) | None => None,
            };
            match rel {
                Some(k) => format!("{} {}", p.codigo, t.t(k)),
                None => p.codigo.clone(),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

const CSS_CRONOGRAMA: &str = r#"body{font:14px/1.35 "Segoe UI",system-ui,sans-serif;margin:0;padding:18px;color:#1d1d22;background:#fff}
h1{font-size:22px;margin:0 0 4px} .sub{color:#6b6b76;font-size:13px;margin-bottom:14px}
.res-g{display:flex;flex-wrap:wrap;gap:10px;margin:0 0 16px} .k{background:#f3f4f8;border-radius:12px;padding:10px 14px;min-width:120px}
.k b{display:block;font-size:18px} .k span{color:#6b6b76;font-size:12px}
table{border-collapse:collapse;width:100%;min-width:980px} th{position:sticky;top:0;background:#eef0f6;text-align:left;font-size:12px;padding:6px;border-bottom:1px solid #d6d8e2}
td{padding:5px 6px;border-bottom:1px solid #eceef3;vertical-align:middle;white-space:nowrap} td.nom{white-space:normal;min-width:220px}
td.n{text-align:right} td.cod{color:#6b6b76;font-size:12px} td.pre{color:#6b6b76;font-size:12px;max-width:120px;overflow:hidden;text-overflow:ellipsis}
tr.res td{font-weight:700;background:#f7f8fb} tr.cri td.nom{color:#c62828}
td.g{width:45%;min-width:420px;padding:0 6px} .pista{position:relative;height:16px}
.barra{position:absolute;top:3px;height:10px;background:#7c93f5;border-radius:4px;overflow:hidden} .barra b{display:block;height:100%;background:#2f49c9}
tr.cri .barra{background:#f28b8b} tr.cri .barra b{background:#c62828} tr.res .barra{background:#30323d;height:6px;top:5px;border-radius:2px} tr.res .barra b{background:#30323d}
.rombo{position:absolute;top:2px;width:11px;height:11px;margin-left:-6px;background:#111;transform:rotate(45deg)}
.escala{position:relative;height:18px;font-size:11px;color:#6b6b76} .mes{position:absolute;top:2px;border-left:1px solid #c9ccd8;padding-left:3px;white-space:nowrap}
.ley{font-size:12px;color:#6b6b76;margin-top:10px} .ley i{display:inline-block;width:18px;height:8px;border-radius:3px;margin:0 4px 0 12px;vertical-align:middle} .ley i.l-res{background:#30323d;height:4px}
@media (prefers-color-scheme:dark){body{color:#e4e2e6;background:#1e1e20} .sub,.k span,td.cod,td.pre,.escala,.ley{color:#9a9aa2}
.k{background:#2a2b30} th{background:#2a2c33;border-bottom-color:#3a3a42} td{border-bottom-color:#2e2f35} tr.res td{background:#25262b}
tr.cri td.nom{color:#ff8a80} tr.res .barra,tr.res .barra b{background:#c9ccd8} .rombo{background:#e4e2e6} .mes{border-left-color:#4a4c58} .ley i.l-res{background:#c9ccd8}}
@media print{th{position:static}}"#;

/// **La pagina del cronograma**.
pub fn cronograma(p: &Proyecto, t: &dyn Textos) -> String {
    let ini = p.inicio();
    let fin = p.fin();
    let dias = match (ini, fin) {
        (Some(a), Some(b)) => a.dias_hasta(&b).max(1) + 1,
        _ => 1,
    };
    let con_avance: Vec<&Tarea> = p
        .tareas
        .iter()
        .filter(|x| !x.resumen && x.avance.is_some() && x.duracion_dias.is_some_and(|d| d > 0.0))
        .collect();
    let avance = (!con_avance.is_empty()).then(|| {
        let peso: f64 = con_avance.iter().filter_map(|x| x.duracion_dias).sum();
        con_avance
            .iter()
            .map(|x| x.avance.unwrap_or(0.0) * x.duracion_dias.unwrap_or(0.0))
            .sum::<f64>()
            / peso
    });
    let criticas = p.tareas.iter().filter(|x| x.critica && !x.resumen).count();
    let actividades = p.tareas.iter().filter(|x| !x.resumen).count();
    let pos = |x: Option<Fecha>| match (ini, x) {
        (Some(i), Some(x)) => {
            i.a_medianoche().minutos_hasta(&x) as f64 / (dias as f64 * 1440.0) * 100.0
        }
        _ => 0.0,
    };
    // Las marcas de los meses sobre la Gantt.
    let nombres_meses = t.t("obra-meses");
    let nombres_meses: Vec<&str> = nombres_meses.split_whitespace().collect();
    let mut meses = String::new();
    if let (Some(a), Some(b)) = (ini, fin) {
        let mut m = a.primero_del_mes();
        while m.dias() <= b.dias() {
            let x = pos(Some(m)).clamp(0.0, 100.0);
            let mes = nombres_meses
                .get(m.mes as usize - 1)
                .map_or_else(|| m.mes.to_string(), |s| s.to_string());
            meses.push_str(&format!(
                r#"<span class="mes" style="left:{}%">{} {}</span>"#,
                f3(x),
                esc(&mes),
                m.ano.rem_euclid(100)
            ));
            m = m.mes_siguiente();
        }
    }
    let mut filas = String::new();
    for x in &p.tareas {
        let clase: Vec<&str> = [
            x.resumen.then_some("res"),
            (x.critica && !x.resumen).then_some("cri"),
            x.hito.then_some("hit"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let izq = pos(x.inicio).clamp(0.0, 100.0);
        let minimo = if x.hito { 0.0 } else { 0.4 };
        let ancho = (pos(x.fin) - pos(x.inicio)).clamp(minimo, (100.0 - izq).max(minimo));
        let barra = if x.inicio.is_none() {
            String::new()
        } else if x.hito {
            format!(r#"<i class="rombo" style="left:{}%"></i>"#, f3(izq))
        } else {
            format!(
                r#"<i class="barra" style="left:{}%;width:{}%"><b style="width:{:.0}%"></b></i>"#,
                f3(izq),
                f3(ancho),
                x.avance.unwrap_or(0.0).clamp(0.0, 100.0)
            )
        };
        let dec = if x.duracion_dias.unwrap_or(0.0) % 1.0 == 0.0 {
            0
        } else {
            1
        };
        filas.push_str(&format!(
            r#"<tr class="{}"><td class="cod">{}</td><td class="nom" style="padding-left:{}px">{}</td>"#,
            clase.join(" "),
            esc(&x.codigo),
            8 + x.nivel * 16,
            esc(&x.nombre)
        ));
        filas.push_str(&format!(
            r#"<td class="n">{}</td><td>{}</td><td>{}</td>"#,
            num(x.duracion_dias, dec),
            corta(x.inicio),
            corta(x.fin)
        ));
        filas.push_str(&format!(
            r#"<td class="n">{}</td><td class="pre">{}</td><td class="g"><div class="pista">{}</div></td></tr>"#,
            x.avance.map(|a| format!("{}%", num(Some(a), 0))).unwrap_or_default(),
            esc(&predecesoras(x, t)),
            barra
        ));
    }
    let tarjeta_avance = avance
        .map(|a| {
            format!(
                r#"<div class="k"><b>{}%</b><span>{}</span></div>"#,
                num(Some(a), 1),
                esc(&t.t("obra-avance-fisico"))
            )
        })
        .unwrap_or_default();
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark"><title>{titulo}</title><style>
{css}
</style></head><body>
<h1>{titulo}</h1><div class="sub">{origen} · {n_act}</div>
<div class="res-g"><div class="k"><b>{ini}</b><span>{r_ini}</span></div><div class="k"><b>{fin}</b><span>{r_fin}</span></div>
<div class="k"><b>{plazo}</b><span>{r_plazo}</span></div>{tarjeta_avance}
<div class="k"><b>{criticas}</b><span>{r_cri}</span></div></div>
<table><thead><tr><th>{c_cod}</th><th>{c_act}</th><th>{c_dias}</th><th>{r_ini}</th><th>{r_fin}</th><th>%</th><th>{c_pre}</th><th><div class="escala">{meses}</div></th></tr></thead>
<tbody>{filas}</tbody></table>
<div class="ley"><i style="background:#2f49c9"></i>{l_av}<i style="background:#c62828"></i>{l_cri}<i class="l-res"></i>{l_res} ◆ {l_hito}</div>
</body></html>"#,
        lang = esc(&t.etiqueta()),
        titulo = esc(&p.nombre),
        css = CSS_CRONOGRAMA,
        origen = esc(p.origen.rotulo()),
        n_act = esc(&t.con("obra-actividades", "n", &actividades.to_string())),
        ini = corta(ini),
        fin = corta(fin),
        r_ini = esc(&t.t("obra-inicio")),
        r_fin = esc(&t.t("obra-fin")),
        plazo = esc(&t.con("obra-dias", "n", &dias.to_string())),
        r_plazo = esc(&t.t("obra-plazo")),
        r_cri = esc(&t.t("obra-criticas")),
        c_cod = esc(&t.t("obra-col-codigo")),
        c_act = esc(&t.t("obra-col-actividad")),
        c_dias = esc(&t.t("obra-col-dias")),
        c_pre = esc(&t.t("obra-col-predecesoras")),
        l_av = esc(&t.t("obra-ley-avance")),
        l_cri = esc(&t.t("obra-ley-critica")),
        l_res = esc(&t.t("obra-ley-resumen")),
        l_hito = esc(&t.t("obra-ley-hito")),
    )
}

const CSS_PRESUPUESTO: &str = r#"body{font:14px/1.4 "Segoe UI",system-ui,sans-serif;margin:0;padding:18px;color:#1d1d22;background:#fff}
h1{font-size:22px;margin:0 0 4px} .sub{color:#6b6b76;font-size:13px;margin-bottom:14px}
.tot{background:#eef3ff;border-radius:14px;padding:14px 16px;margin-bottom:14px} .tot b{font-size:26px;display:block} .tot span{color:#6b6b76;font-size:12px}
.cr{position:relative;display:flex;justify-content:space-between;gap:10px;padding:7px 10px;margin:4px 0;border-radius:8px;background:#f6f7fa;overflow:hidden;font-size:13px}
.cr i{position:absolute;left:0;bottom:0;height:3px;background:#3b5bdb} .cr span{flex:1}
table{border-collapse:collapse;width:100%;margin-top:12px} th{background:#eef0f6;text-align:left;font-size:12px;padding:6px;border-bottom:1px solid #d6d8e2;position:sticky;top:0}
td{padding:6px;border-bottom:1px solid #eceef3;vertical-align:top} td.r{text-align:right;white-space:nowrap} td.cod{color:#6b6b76;font-size:12px;white-space:nowrap}
tr.cap td{font-weight:700;background:#f4f6fb} tr.cap.n0 td{background:#e8ecf8}
summary{cursor:pointer} details[open] summary{font-weight:600} .txt{color:#4a4a55;font-size:13px;margin:6px 0}
table.med{margin:6px 0 2px;font-size:12px;background:#fafbfd} table.med th{position:static;background:#f0f2f7} table.med td{padding:3px 6px}
@media (prefers-color-scheme:dark){body{color:#e4e2e6;background:#1e1e20} .sub,.tot span,td.cod{color:#9a9aa2} .txt{color:#b8b8c0}
.tot{background:#232a40} .cr{background:#2a2b30} .cr i{background:#7c93f5} th{background:#2a2c33;border-bottom-color:#3a3a42} td{border-bottom-color:#2e2f35}
tr.cap td{background:#25262b} tr.cap.n0 td{background:#2a2f40} table.med{background:#232428} table.med th{background:#2a2c33}}
@media print{th{position:static}}"#;

/// Un importe del presupuesto: miles con coma y dos decimales.
fn m(v: Option<f64>, dec: usize) -> String {
    v.map(|v| agrupado(v, dec, ",")).unwrap_or_default()
}

fn fila_presupuesto(s: &mut String, nd: &Nodo, nivel: usize, numero: &str, t: &dyn Textos) {
    if nd.es_capitulo {
        s.push_str(&format!(
            r#"<tr class="cap n{nivel}"><td class="cod">{numero}</td><td class="des" colspan="4" style="padding-left:{}px">{}</td><td class="r">{}</td></tr>"#,
            6 + nivel * 14,
            esc(&nd.resumen),
            m(Some(nd.importe()), 2)
        ));
        for (i, h) in nd.hijos.iter().enumerate() {
            let sub = if numero.is_empty() {
                format!("{}", i + 1)
            } else {
                format!("{numero}.{:02}", i + 1)
            };
            fila_presupuesto(s, h, nivel + 1, &sub, t);
        }
        return;
    }
    let mut detalle = String::new();
    if !nd.texto.trim().is_empty() {
        detalle.push_str(&format!(r#"<p class="txt">{}</p>"#, esc(&nd.texto)));
    }
    if let Some(ls) = nd
        .medicion
        .as_ref()
        .map(|x| &x.lineas)
        .filter(|l| !l.is_empty())
    {
        detalle.push_str(&format!(
            r#"<table class="med"><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>"#,
            esc(&t.t("obra-medicion")),
            esc(&t.t("obra-med-unidades")),
            esc(&t.t("obra-med-largo")),
            esc(&t.t("obra-med-ancho")),
            esc(&t.t("obra-med-alto")),
            esc(&t.t("obra-col-parcial")),
        ));
        for l in ls {
            detalle.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                esc(&l.comentario),
                m(l.unidades, 2),
                m(l.largo, 2),
                m(l.ancho, 2),
                m(l.alto, 2),
                m(l.parcial, 2)
            ));
        }
        detalle.push_str("</table>");
    }
    if !nd.hijos.is_empty() {
        detalle.push_str(&format!(
            r#"<table class="med"><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>"#,
            esc(&t.t("obra-recurso")),
            esc(&t.t("obra-med-unidades")),
            esc(&t.t("obra-cantidad")),
            esc(&t.t("obra-precio")),
            esc(&t.t("obra-col-parcial")),
        ));
        for h in &nd.hijos {
            detalle.push_str(&format!(
                "<tr><td>{} · {}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                esc(&h.codigo),
                esc(&h.resumen),
                esc(&h.unidad),
                m(Some(h.cantidad), 4),
                m(Some(h.precio), 2),
                m(Some(h.importe()), 2)
            ));
        }
        detalle.push_str("</table>");
    }
    let desc = if detalle.is_empty() {
        esc(&nd.resumen)
    } else {
        format!(
            "<details><summary>{}</summary>{detalle}</details>",
            esc(&nd.resumen)
        )
    };
    s.push_str(&format!(
        r#"<tr class="par"><td class="cod">{numero}</td><td class="des" style="padding-left:{}px">{desc}</td><td>{}</td><td class="r">{}</td><td class="r">{}</td><td class="r">{}</td></tr>"#,
        6 + nivel * 14,
        esc(&nd.unidad),
        m(Some(nd.cantidad), 2),
        m(Some(nd.precio), 2),
        m(Some(nd.importe()), 2)
    ));
}

/// **La pagina del presupuesto**.
pub fn presupuesto(o: &Presupuesto, t: &dyn Textos) -> String {
    let mut s = String::new();
    for (i, h) in o.raiz.hijos.iter().enumerate() {
        fila_presupuesto(&mut s, h, 0, &format!("{:02}", i + 1), t);
    }
    let total = o.raiz.importe();
    let resumen: String = o
        .raiz
        .hijos
        .iter()
        .filter(|c| c.es_capitulo)
        .map(|c| {
            let pct = if total > 0.0 {
                c.importe() / total * 100.0
            } else {
                0.0
            };
            format!(
                r#"<div class="cr"><span>{}</span><b>{}</b><i style="width:{:.1}%"></i></div>"#,
                esc(&c.resumen),
                m(Some(c.importe()), 2),
                pct
            )
        })
        .collect();
    let clase = if o.certificacion {
        t.t("obra-certificacion")
    } else {
        t.t("obra-presupuesto")
    };
    let hecho_con = if o.programa.trim().is_empty() {
        String::new()
    } else {
        format!(
            " · {}",
            esc(&t.con("obra-hecho-con", "programa", &o.programa))
        )
    };
    let rotulo_total = if o.certificacion {
        t.t("obra-valorizado")
    } else {
        t.t("obra-total")
    };
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark"><title>{titulo}</title><style>
{css}
</style></head><body>
<h1>{titulo}</h1><div class="sub">{clase} BC3{hecho_con} · {partidas}</div>
<div class="tot"><b>{total}</b><span>{rotulo_total}</span></div>
{resumen}
<table><thead><tr><th>{c_item}</th><th>{c_desc}</th><th>{c_und}</th><th>{c_met}</th><th>{c_pu}</th><th>{c_par}</th></tr></thead><tbody>{s}</tbody></table>
</body></html>"#,
        lang = esc(&t.etiqueta()),
        titulo = esc(&o.titulo),
        css = CSS_PRESUPUESTO,
        clase = esc(&clase),
        partidas = esc(&t.con("obra-partidas", "n", &o.partidas.to_string())),
        total = m(Some(total), 2),
        rotulo_total = esc(&rotulo_total),
        c_item = esc(&t.t("obra-col-item")),
        c_desc = esc(&t.t("obra-col-descripcion")),
        c_und = esc(&t.t("obra-col-unidad")),
        c_met = esc(&t.t("obra-col-metrado")),
        c_pu = esc(&t.t("obra-col-precio-unitario")),
        c_par = esc(&t.t("obra-col-parcial")),
    )
}
