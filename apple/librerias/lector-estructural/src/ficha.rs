//! **La ficha de cada pieza**, para enseñarla al tocarla: su etiqueta, su sección, su material, su longitud, sus
//! nudos con sus coordenadas, su piso, sus apoyos y sus cargas, con **las unidades del archivo**. Los nombres de los
//! renglones van en español (la app los dice en su idioma).

use crate::geometria::{De, Pieza};
use crate::modelo::*;
use crate::texto::corto;

/// Una medida con su unidad de longitud («6000 mm»).
pub fn largo(m: &ModeloEstructural, x: f64) -> String {
    let u = m.unidades.l();
    if u.is_empty() {
        corto(x)
    } else {
        format!("{} {u}", corto(x))
    }
}

/// Un nudo con sus coordenadas («12 · (0, 6000, 3000) mm»).
pub fn nudo(m: &ModeloEstructural, i: usize) -> String {
    let Some(n) = m.nudos.get(i) else {
        return String::new();
    };
    let u = m.unidades.l();
    let q = m.como_en_el_archivo(n.p);
    let c = format!("({}, {}, {})", corto(q[0]), corto(q[1]), corto(q[2]));
    let mut s = format!("{} · {c}", n.nombre);
    if !u.is_empty() {
        s.push(' ');
        s.push_str(u);
    }
    if m.formato == Formato::Etabs
        && let Some(p) = n.piso.and_then(|p| m.pisos.get(p))
    {
        s.push_str(&format!(" · {}", p.nombre));
    }
    s
}

/// Las medidas de una forma, en las unidades del archivo («h 500 × b 300 mm»).
pub fn medidas(m: &ModeloEstructural, f: &Forma) -> Option<String> {
    let u = m.unidades.l();
    let c = corto;
    let t = match *f {
        Forma::Rectangular { h, b } => format!("{} × {}", c(h), c(b)),
        Forma::Circular { d } => format!("Ø {}", c(d)),
        Forma::Tubo { d, t } => format!("Ø {} × {}", c(d), c(t)),
        Forma::Cajon { h, b, tf, tw } => format!("{} × {} × {}/{}", c(h), c(b), c(tf), c(tw)),
        Forma::I { h, b, tf, tw, .. }
        | Forma::T { h, b, tf, tw }
        | Forma::Canal { h, b, tf, tw }
        | Forma::Angulo { h, b, tf, tw } => format!("{} × {} · {} / {}", c(h), c(b), c(tf), c(tw)),
        Forma::Desconocida => return None,
    };
    Some(if u.is_empty() { t } else { format!("{t} {u}") })
}

fn material(m: &ModeloEstructural, n: &str) -> String {
    match m.material(n).and_then(|x| x.tipo.clone()) {
        Some(t) if !t.eq_ignore_ascii_case(n) => format!("{n} ({t})"),
        _ => n.to_string(),
    }
}

/// **La ficha** de una pieza de la escena: renglones (nombre, valor).
pub fn de_pieza(m: &ModeloEstructural, p: &Pieza) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    let mut add = |k: &str, x: String| {
        if !x.trim().is_empty() {
            v.push((k.to_string(), x));
        }
    };
    add("Etiqueta", p.nombre.clone());
    add("Tipo de elemento", p.clase.nombre().to_string());
    let piso = |x: Option<usize>| {
        x.and_then(|k| m.pisos.get(k))
            .map(|p| p.nombre.clone())
            .unwrap_or_default()
    };
    let mut cargas: Vec<(String, String)> = Vec::new();
    match p.de {
        De::Barra(k) => {
            let Some(b) = m.barras.get(k) else { return v };
            if let Some(s) = b.seccion.as_deref() {
                add("Sección", s.to_string());
                if let Some(sec) = m.seccion(s) {
                    add("Forma", sec.forma_texto.clone());
                    if let Some(t) = medidas(m, &sec.forma) {
                        add(
                            if sec.aproximada {
                                "Medidas (aprox.)"
                            } else {
                                "Medidas"
                            },
                            t,
                        );
                    }
                }
            } else {
                add("Sección", "—".into());
            }
            if let Some(mat) = m.material_de_barra(b) {
                add("Material", material(m, mat));
            }
            add("Longitud", largo(m, m.longitud(b)));
            add("Nudo I", nudo(m, b.i));
            add("Nudo J", nudo(m, b.j));
            add("Piso", piso(b.piso));
            if b.angulo != 0.0 {
                add("Ángulo", format!("{}°", corto(b.angulo)));
            }
            if b.punto_cardinal != 10 {
                add("Punto de inserción", b.punto_cardinal.to_string());
            }
            cargas.extend(
                m.cargas_de(Sobre::Barra(k))
                    .map(|c| (c.patron.clone(), c.texto.clone())),
            );
        }
        De::Area(k) => {
            let Some(a) = m.areas.get(k) else { return v };
            if let Some(s) = a.seccion.as_deref() {
                add("Sección", s.to_string());
                if let Some(t) = m.seccion_de_area(s).and_then(|x| x.tipo.clone()) {
                    add("Forma", t);
                }
            }
            if let Some(mat) = m.material_de_area(a) {
                add("Material", material(m, mat));
            }
            if let Some(e) = a.espesor {
                add("Espesor", largo(m, e));
            }
            let pts: Vec<[f64; 3]> = a.nudos.iter().map(|&i| m.nudos[i].p).collect();
            let sup = superficie(&pts);
            if sup > 0.0 {
                let u = m.unidades.l();
                let a = m.unidades.a_metros;
                add(
                    "Superficie",
                    match u {
                        "" => corto(sup),
                        "m" => format!("{} m²", corto(sup)),
                        _ => format!("{} {u}² ({} m²)", corto(sup), corto(sup * a * a)),
                    },
                );
            }
            add("Piso", piso(a.piso));
            add(
                "Nudos",
                a.nudos
                    .iter()
                    .map(|&i| nudo(m, i))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            cargas.extend(
                m.cargas_de(Sobre::Area(k))
                    .map(|c| (c.patron.clone(), c.texto.clone())),
            );
        }
        De::Solido(k) => {
            let Some(s) = m.solidos.get(k) else { return v };
            add(
                "Nudos",
                s.nudos
                    .iter()
                    .map(|&i| nudo(m, i))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
        De::Apoyo(k) => {
            let Some(a) = m.apoyos.get(k) else { return v };
            add("Nudo", nudo(m, a.nudo));
            add(
                "Tipo de apoyo",
                match a.clase() {
                    ClaseDeApoyo::Empotrado => "Empotrado",
                    ClaseDeApoyo::Articulado => "Articulado",
                    ClaseDeApoyo::Deslizante => "Deslizante",
                    ClaseDeApoyo::Muelle => "Muelle",
                }
                .into(),
            );
            add("Restricciones", a.texto());
            if a.muelle && a.clase() != ClaseDeApoyo::Muelle {
                add("Muelle", "✓".into());
            }
            add("Piso", piso(m.nudos.get(a.nudo).and_then(|n| n.piso)));
            cargas.extend(
                m.cargas_de(Sobre::Nudo(a.nudo))
                    .map(|c| (c.patron.clone(), c.texto.clone())),
            );
        }
    }
    for (patron, t) in cargas.into_iter().take(40) {
        v.push((format!("Carga {patron}").trim().to_string(), t));
    }
    v
}

/// La superficie de un polígono 3D (en unidades²).
pub fn superficie(p: &[[f64; 3]]) -> f64 {
    let mut n = [0.0; 3];
    for k in 0..p.len() {
        let (a, b) = (p[k], p[(k + 1) % p.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
}

/// **El resumen del modelo**: programa, unidades, cuántos de cada cosa y los avisos.
pub fn resumen(m: &ModeloEstructural) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    v.push((
        "Programa".into(),
        m.programa
            .clone()
            .unwrap_or_else(|| m.formato.programa().to_string()),
    ));
    v.push((
        "Unidades".into(),
        if m.unidades.declaradas {
            m.unidades.texto()
        } else {
            "—".into()
        },
    ));
    v.push(("Nudos".into(), m.nudos.len().to_string()));
    let cuenta = |t: TipoBarra| m.barras.iter().filter(|b| b.tipo == t).count();
    for (n, t) in [
        ("Vigas", TipoBarra::Viga),
        ("Columnas", TipoBarra::Columna),
        ("Arriostres", TipoBarra::Arriostre),
        ("Barras", TipoBarra::Barra),
        ("Enlaces", TipoBarra::Enlace),
        ("Cables", TipoBarra::Cable),
        ("Tendones", TipoBarra::Tendon),
    ] {
        let k = cuenta(t);
        if k > 0 {
            v.push((n.into(), k.to_string()));
        }
    }
    let areas = |t: TipoArea| m.areas.iter().filter(|a| a.tipo == t).count();
    for (n, t) in [
        ("Losas", TipoArea::Losa),
        ("Muros", TipoArea::Muro),
        ("Rampas", TipoArea::Rampa),
        ("Áreas", TipoArea::Area),
    ] {
        let k = areas(t);
        if k > 0 {
            v.push((n.into(), k.to_string()));
        }
    }
    if !m.solidos.is_empty() {
        v.push(("Sólidos".into(), m.solidos.len().to_string()));
    }
    v.push(("Apoyos".into(), m.apoyos.len().to_string()));
    if !m.pisos.is_empty() {
        v.push((
            if m.pisos.iter().any(|p| !p.deducido) {
                "Pisos"
            } else {
                "Niveles"
            }
            .into(),
            m.pisos.len().to_string(),
        ));
    }
    if !m.secciones.is_empty() {
        v.push(("Secciones".into(), m.secciones.len().to_string()));
    }
    if !m.materiales.is_empty() {
        v.push((
            "Materiales".into(),
            m.materiales
                .iter()
                .map(|x| x.nombre.clone())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }
    if !m.cargas.is_empty() {
        v.push(("Cargas".into(), m.cargas.len().to_string()));
    }
    let aproximadas = m
        .barras
        .iter()
        .filter_map(|b| b.seccion.as_deref())
        .any(|s| m.seccion(s).is_some_and(|x| x.aproximada));
    if aproximadas {
        v.push(("Avisos".into(), "Algunas secciones se dibujan con medidas aproximadas (por el nombre del perfil o por su área e inercia)".into()));
    }
    for a in &m.avisos {
        v.push(("Avisos".into(), a.clone()));
    }
    v
}

/// **Las tablas de las definiciones** (secciones, secciones de área, materiales y pisos) para los formatos que no las
/// traen como tablas (ETABS `.e2k`, STAAD, OpenSees, Robot). Con los nombres de columna en inglés, como las de CSI;
/// las medidas, en las unidades del archivo.
pub fn tablas_de_definiciones(m: &ModeloEstructural) -> Vec<Tabla> {
    let mut v = Vec::new();
    let ya = |n: &str| {
        m.tablas
            .iter()
            .any(|t| t.clase == "definicion" && t.nombre.contains(n))
    };
    let u = m.unidades.l().to_string();
    let con_u = |t: &str| {
        if u.is_empty() {
            t.to_string()
        } else {
            format!("{t} ({u})")
        }
    };
    if !m.secciones.is_empty() && !ya("FRAME SECTION") {
        let mut t = Tabla::nueva(
            "FRAME SECTIONS",
            "definicion",
            &[
                "Name",
                "Shape",
                &con_u("Dimensions"),
                "Material",
                "Approximate",
            ],
        );
        for s in &m.secciones {
            let d = medidas(m, &s.forma)
                .map(|x| x.trim_end_matches(u.as_str()).trim().to_string())
                .unwrap_or_default();
            t.filas.push(vec![
                s.nombre.clone(),
                s.forma_texto.clone(),
                d,
                s.material.clone().unwrap_or_default(),
                if s.aproximada {
                    "Yes".into()
                } else {
                    String::new()
                },
            ]);
        }
        v.push(t);
    }
    if !m.secciones_de_area.is_empty() && !ya("AREA SECTION") && !ya("SLAB PROPERTY") {
        let mut t = Tabla::nueva(
            "AREA SECTIONS",
            "definicion",
            &["Name", "Type", &con_u("Thickness"), "Material"],
        );
        for s in &m.secciones_de_area {
            t.filas.push(vec![
                s.nombre.clone(),
                s.tipo.clone().unwrap_or_default(),
                s.espesor.map(corto).unwrap_or_default(),
                s.material.clone().unwrap_or_default(),
            ]);
        }
        v.push(t);
    }
    if !m.materiales.is_empty() && !ya("MATERIAL") {
        let mut t = Tabla::nueva("MATERIALS", "definicion", &["Name", "Type", "Properties"]);
        for x in &m.materiales {
            t.filas.push(vec![
                x.nombre.clone(),
                x.tipo.clone().unwrap_or_default(),
                x.propiedades
                    .iter()
                    .take(12)
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(" "),
            ]);
        }
        v.push(t);
    }
    if !m.pisos.is_empty() && !ya("STORY") {
        let mut t = Tabla::nueva(
            if m.pisos.iter().all(|p| p.deducido) {
                "LEVELS"
            } else {
                "STORIES"
            },
            "definicion",
            &["Name", &con_u("Elevation")],
        );
        for p in m.pisos.iter().rev() {
            t.filas.push(vec![p.nombre.clone(), corto(p.cota)]);
        }
        v.push(t);
    }
    v
}
