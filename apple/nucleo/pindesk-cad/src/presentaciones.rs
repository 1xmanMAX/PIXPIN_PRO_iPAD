//! **Las presentaciones de un plano** (Android 0.237, `herramientas/pixpin-cad-android/src/
//! presentaciones.rs`; el usuario: «además del modelo, algunos traen plano para ver con membrete y
//! todo incluido»): cada pestaña de AutoCAD (LAYOUT) con su espacio papel —la lámina, el cajetín
//! con sus atributos, textos, sombreados— y, en cada ventana gráfica (VIEWPORT), el modelo a su
//! escala y giro, recortado a su marco o a su contorno de recorte.
//!
//! Sale un PXCAD como el del modelo, en las coordenadas del papel: el visor lo enseña igual (zoom,
//! medir, anotar, imprimir). Ver `docs/presentaciones-del-plano.md`.
//!
//! La ventana del espacio papel (la nº 1 de cada presentación, la propia hoja) no es una ventana al
//! modelo: no se dibuja. En un DXF se sabe por su número (69); un DWG no lo guarda, y es la
//! primera de su bloque (la que AutoCAD crea con la presentación) si contiene a las demás.

use std::collections::HashSet;

use lector_cad::{Bloque, Dibujo, Entidad, Forma, Presentacion, TipoPolilinea, Ventana};

use crate::convertir::{Afin, COLOR_7, Convertidor, Cuentas, color_resuelto, ocs};
use crate::modelo::Modelo;
use crate::recorte::Recorte;
use crate::teselar;

/// El color del borde de la lámina: un gris que se ve con fondo claro y oscuro.
const COLOR_DE_LA_LAMINA: u32 = 0xff8c_8c8c;

/// Las presentaciones con algo dibujado, en el orden de sus pestañas: su nombre y el índice de su
/// bloque en [`Dibujo::bloques`]. Sin la del modelo ni las vacías (una presentación recién creada
/// solo tiene su ventana del espacio papel).
pub fn con_contenido(doc: &Dibujo) -> Vec<(String, usize)> {
    let mut v: Vec<&Presentacion> = doc.presentaciones.iter().collect();
    v.sort_by_key(|p| p.orden);
    let mut vistos = HashSet::new();
    let mut out = Vec::new();
    for p in v {
        if p.nombre.eq_ignore_ascii_case("Model") || p.bloque.eq_ignore_ascii_case("*Model_Space") {
            continue;
        }
        let Some(i) = doc.indice_bloque(&p.bloque) else {
            continue;
        };
        if !vistos.insert(i) {
            continue;
        }
        let Some(b) = doc.bloques.get(i) else {
            continue;
        };
        let general = ventana_general(b);
        let algo = b.entidades.iter().enumerate().any(|(k, e)| match &e.forma {
            Forma::Ventana(vt) => Some(k) != general && util(vt),
            _ => true,
        });
        if algo {
            out.push((p.nombre.clone(), i));
        }
    }
    out
}

/// Los nombres de [`con_contenido`].
pub fn nombres(doc: &Dibujo) -> Vec<String> {
    con_contenido(doc).into_iter().map(|(n, _)| n).collect()
}

/// Los nombres, uno por renglón (lo que se deja al lado del plano leído, como Android:
/// `<plano>.pxcad.presentaciones`).
pub fn en_texto(nombres: &[String]) -> String {
    nombres
        .iter()
        .map(|n| {
            n.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect::<String>()
                + "\n"
        })
        .collect()
}

/// Lo de [`en_texto`] leído (los renglones vacíos, fuera).
pub fn de_texto(t: &str) -> Vec<String> {
    t.lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .map(str::to_string)
        .collect()
}

/// **La huella del nombre de una presentación**, para lo que va aparte de lo del modelo (lo
/// anotado, los marcadores): el FNV-1a de 64 bits de su nombre en hexadecimal, los 12 primeros
/// (`LectorDePlanos.claveDe` de Android). Por el nombre: si se añade o se mueve otra pestaña, lo
/// suyo sigue con ella.
pub fn huella(nombre: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in nombre.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")[..12].to_string()
}

/// **Cuál pide el menú de las presentaciones**: el id `id` del menú, cuyas entradas empiezan en
/// `base` («Modelo») y siguen con las `n` presentaciones. `Some(None)`: el modelo; `None`: no es
/// de este menú.
pub fn del_menu(id: u32, base: u32, n: usize) -> Option<Option<usize>> {
    let k = id.checked_sub(base)? as usize;
    match k {
        0 => Some(None),
        k if k <= n => Some(Some(k - 1)),
        _ => None,
    }
}

/// La presentacion de al lado de `actual` (`paso` 1: la siguiente; -1: la
/// anterior; «Modelo» va antes de la primera), si la hay.
pub fn de_al_lado(actual: Option<usize>, n: usize, paso: i32) -> Option<Option<usize>> {
    let k = actual.map_or(0, |i| i as i64 + 1) + paso as i64;
    if !(0..=n as i64).contains(&k) {
        return None;
    }
    Some((k > 0).then(|| (k - 1) as usize))
}

/// **Dónde está ahora la presentación elegida** (`n`, de nombre `nombre`) en la lista `lista`
/// (la del plano leído de nuevo, que pudo cambiar en el PC donde se dibujó): por su nombre si
/// está, si no por su sitio si allí sigue el mismo; `None`: ya no está.
pub fn buscar(lista: &[String], n: usize, nombre: &str) -> Option<usize> {
    if lista.get(n).is_some_and(|x| x == nombre) {
        return Some(n);
    }
    lista.iter().position(|x| x == nombre)
}

/// Si una ventana enseña algo: encendida y con medidas.
fn util(v: &Ventana) -> bool {
    v.estado & 0x20000 == 0
        && v.alto_vista > 0.0
        && v.alto > 0.0
        && v.ancho > 0.0
        && v.alto_vista.is_finite()
}

/// La ventana del espacio papel (su índice en el bloque), si la hay.
fn ventana_general(b: &Bloque) -> Option<usize> {
    let ventanas: Vec<(usize, &Ventana)> = b
        .entidades
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            if let Forma::Ventana(v) = &e.forma {
                Some((i, &**v))
            } else {
                None
            }
        })
        .collect();
    if ventanas.iter().any(|(_, v)| v.id != 0) {
        return ventanas.iter().find(|(_, v)| v.id == 1).map(|(i, _)| *i);
    }
    // Un DWG: la primera, si las demás caen dentro de ella (la hoja las contiene a todas).
    let (i, g) = *ventanas.first()?;
    let dentro = |v: &Ventana| {
        let m = 1e-6 * (1.0 + g.ancho + g.alto);
        (v.centro[0] - v.ancho / 2.0) >= g.centro[0] - g.ancho / 2.0 - m
            && (v.centro[0] + v.ancho / 2.0) <= g.centro[0] + g.ancho / 2.0 + m
            && (v.centro[1] - v.alto / 2.0) >= g.centro[1] - g.alto / 2.0 - m
            && (v.centro[1] + v.alto / 2.0) <= g.centro[1] + g.alto / 2.0 + m
    };
    let todas_dentro = ventanas.len() > 1 && ventanas.iter().skip(1).all(|(_, v)| dentro(v));
    // La del papel mira al papel: su vista es ella misma (mismo centro y alto, sin objetivo ni
    // giro). Una ventana al modelo casi nunca.
    let m = 1e-6 * (1.0 + g.alto.abs() + g.centro[0].abs() + g.centro[1].abs());
    let de_papel = (g.alto_vista - g.alto).abs() <= m
        && (g.centro_vista[0] - g.centro[0]).abs() <= m
        && (g.centro_vista[1] - g.centro[1]).abs() <= m
        && g.objetivo.iter().all(|x| x.abs() <= m)
        && g.giro.abs() < 1e-9;
    (todas_dentro || de_papel).then_some(i)
}

/// **Del modelo al papel por una ventana**: el punto P del modelo se mira desde su dirección hacia
/// su objetivo T (el sistema de la vista, DCS), girado lo que diga su giro (`VIEWTWIST`: el modelo
/// se ve girado ese ángulo, contra reloj), y el centro de la vista c (en el DCS) cae en el centro de
/// la ventana con la escala alto de la ventana / alto de la vista:
/// `papel = centro + s · (R(giro) · DCS(P − T) − c)`.
pub fn matriz_de_ventana(v: &Ventana) -> Option<Afin> {
    if !util(v) {
        return None;
    }
    let s = v.alto / v.alto_vista;
    let d = v.direccion;
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    // Los ejes x e y de la vista en el sistema del modelo.
    let (x, y, z) = if !(n > 0.0) || (d[0].abs() + d[1].abs()) <= 1e-9 * n {
        let z = if d[2] < 0.0 { -1.0 } else { 1.0 };
        ([z, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, z])
    } else {
        let z = [d[0] / n, d[1] / n, d[2] / n];
        // x = Z del mundo por z; y = z por x.
        let h = (z[0] * z[0] + z[1] * z[1]).sqrt();
        let x = [-z[1] / h, z[0] / h, 0.0];
        let y = [
            z[1] * x[2] - z[2] * x[1],
            z[2] * x[0] - z[0] * x[2],
            z[0] * x[1] - z[1] * x[0],
        ];
        (x, y, z)
    };
    let (sn, cs) = v.giro.sin_cos();
    // Fila i de s · R(giro) · [x; y].
    let fila = |a: f64, b: f64| {
        [
            s * (a * x[0] + b * y[0]),
            s * (a * x[1] + b * y[1]),
            s * (a * x[2] + b * y[2]),
        ]
    };
    let (f0, f1) = (fila(cs, -sn), fila(sn, cs));
    let t = v.objetivo;
    let mov = |f: [f64; 3], c: f64, cv: f64| c - s * cv - (f[0] * t[0] + f[1] * t[1] + f[2] * t[2]);
    let m = Afin {
        m: [
            [f0[0], f0[1], f0[2], mov(f0, v.centro[0], v.centro_vista[0])],
            [f1[0], f1[1], f1[2], mov(f1, v.centro[1], v.centro_vista[1])],
            [s * z[0], s * z[1], s * z[2], 0.0],
        ],
    };
    m.m.iter().flatten().all(|k| k.is_finite()).then_some(m)
}

/// El marco de una ventana en el papel.
fn marco(v: &Ventana) -> [[f64; 2]; 4] {
    let (w, h, c) = (v.ancho / 2.0, v.alto / 2.0, v.centro);
    [
        [c[0] - w, c[1] - h],
        [c[0] + w, c[1] - h],
        [c[0] + w, c[1] + h],
        [c[0] - w, c[1] + h],
    ]
}

/// El contorno de una entidad que recorta una ventana (en el papel).
fn contorno(e: &Entidad) -> Option<Vec<[f64; 2]>> {
    let pts: Vec<[f64; 2]> = match &e.forma {
        Forma::Polilinea {
            tipo: TipoPolilinea::D3,
            vertices,
            ..
        } => vertices.iter().map(|v| [v.p[0], v.p[1]]).collect(),
        Forma::Polilinea {
            vertices,
            elevacion,
            normal,
            ..
        } => {
            let t = ocs(normal);
            let v: Vec<([f64; 2], f64)> = vertices
                .iter()
                .map(|v| ([v.p[0], v.p[1]], v.bulto))
                .collect();
            crate::convertir::polilinea_2d(&v, true)
                .into_iter()
                .map(|q| t.punto(q[0], q[1], *elevacion))
                .collect()
        }
        Forma::Circulo {
            centro,
            radio,
            normal,
        } => {
            let t = ocs(normal);
            teselar::circulo([centro[0], centro[1]], *radio)
                .into_iter()
                .map(|q| t.punto(q[0], q[1], centro[2]))
                .collect()
        }
        Forma::Elipse(fv) => {
            let lector_cad::modelo::Elipse {
                centro, eje, razon, ..
            } = &**fv;
            teselar::elipse(
                [centro[0], centro[1]],
                [eje[0], eje[1]],
                *razon,
                0.0,
                std::f64::consts::TAU,
            )
        }
        Forma::Spline(fv) if fv.control.len() >= 2 => teselar::spline(
            (fv.grado).max(1) as usize,
            &fv.nudos,
            &fv.control,
            &fv.pesos,
        ),
        _ => return None,
    };
    (pts.len() >= 3).then_some(pts)
}

/// **La lámina** en el papel: el papel de su configuración de impresión si lo trae (en las unidades
/// del papel, con sus márgenes y el origen de la zona imprimible), o sus límites. Ninguna si lo
/// dibujado cae del todo fuera (con lo de impresión mal leído, mejor sin lámina que con una que miente).
///
/// **Los límites mandan si miden lo que el papel** (Android 0.239, 19-nov-2026, el usuario: «algunas
/// líneas salen desfasadas, en especial en los membretes»; ver
/// `docs/presentaciones-desfase-para-el-pc.md` de Android): AutoCAD deja en los límites de la
/// presentación el papel tal como lo enseña, en su sitio. Con un trazado por ventana o centrado, ese
/// sitio no sale del origen de impresión (que sigue en 0): la lámina calculada con él caía corrida y
/// su borde gris cruzaba el cajetín y las ventanas, a unos milímetros del marco de verdad.
fn lamina(p: &Presentacion, contenido: Option<[f64; 4]>) -> Option<[f64; 4]> {
    let mut candidatas = Vec::new();
    let limites = [p.lim_min[0], p.lim_min[1], p.lim_max[0], p.lim_max[1]];
    let limites_buenos =
        limites.iter().all(|v| v.is_finite()) && limites[2] > limites[0] && limites[3] > limites[1];
    if let Some(pp) = &p.papel {
        let k = if pp.unidades == 0 { 1.0 / 25.4 } else { 1.0 };
        let [izq, abajo, der, arriba] = pp.margenes;
        let (w, h, l, b) = match pp.giro.rem_euclid(4) {
            1 => (pp.alto, pp.ancho, abajo, der),
            2 => (pp.ancho, pp.alto, der, arriba),
            3 => (pp.alto, pp.ancho, arriba, izq),
            _ => (pp.ancho, pp.alto, izq, abajo),
        };
        let x0 = -(l + pp.origen[0]) * k;
        let y0 = -(b + pp.origen[1]) * k;
        let (w, h) = (w * k, h * k);
        let tol = 1e-3 * (w.abs() + h.abs()) + 1e-6;
        if limites_buenos
            && ((limites[2] - limites[0]) - w).abs() <= tol
            && ((limites[3] - limites[1]) - h).abs() <= tol
        {
            candidatas.push(limites);
        }
        candidatas.push([x0, y0, x0 + w, y0 + h]);
    }
    if limites_buenos {
        candidatas.push(limites);
    }
    let buena = |c: &[f64; 4]| c.iter().all(|v| v.is_finite()) && c[2] > c[0] && c[3] > c[1];
    let Some(con) = contenido else {
        return candidatas.into_iter().find(buena);
    };
    // Que lo dibujado caiga en ella (algo puede salirse, como en AutoCAD; del todo fuera, no es ella).
    candidatas
        .into_iter()
        .filter(buena)
        .find(|c| !(con[0] > c[2] || con[2] < c[0] || con[1] > c[3] || con[3] < c[1]))
}

/// La capa de una entidad del papel se ve y se imprime (la «Defpoints» de AutoCAD nunca se imprime).
fn capa_imprime(doc: &Dibujo, capa: u32) -> bool {
    doc.capas
        .get(capa as usize)
        .is_none_or(|l| l.visible() && l.imprimible && !l.nombre.eq_ignore_ascii_case("Defpoints"))
}

/// **La presentación `n`** de [`con_contenido`] en un [`Modelo`], en las coordenadas del papel.
pub fn convertir(doc: &mut Dibujo, n: usize) -> Result<(Modelo, Cuentas), String> {
    let lista = con_contenido(doc);
    let Some((nombre, b)) = lista.get(n).cloned() else {
        return Err("Esa presentación no está en el plano".into());
    };
    // Las cajas de lo del modelo, para no dibujar en cada ventana lo que cae lejos de ella.
    lector_cad::caja::calcular(doc, 16);
    let doc: &Dibujo = doc;
    let pres = doc
        .presentaciones
        .iter()
        .find(|p| p.nombre == nombre)
        .cloned()
        .unwrap_or_default();
    let papel = &doc.bloques[b];
    let general = ventana_general(papel);
    let i_modelo = doc.indice_modelo();
    let mut conv = Convertidor::nuevo(doc);
    // Medir en una presentación es medir en el papel: milímetros o pulgadas.
    conv.constructor().unidades = match (pres.papel.map(|p| p.unidades), doc.cabecera.medicion) {
        (Some(0), _) => 1,
        (Some(1), _) | (_, Some(1)) => 4,
        (_, Some(0)) => 1,
        _ => doc.cabecera.insunits.max(0) as u32,
    };
    // Lo del papel: el cajetín, sus atributos, los textos, sombreados... (las ventanas no dibujan nada).
    conv.dibujar_con(
        &papel.entidades,
        &[],
        None,
        Afin::IDENTIDAD,
        HashSet::new(),
        false,
    );
    let mut contenido: Option<[f64; 4]> = None;
    let mut sumar = |c: [f64; 4]| {
        contenido = Some(match contenido {
            None => c,
            Some(a) => [
                a[0].min(c[0]),
                a[1].min(c[1]),
                a[2].max(c[2]),
                a[3].max(c[3]),
            ],
        })
    };
    // Las ventanas: el modelo recortado en cada una.
    let por_handle: std::collections::HashMap<u64, &Entidad> = papel
        .entidades
        .iter()
        .filter(|e| e.handle != 0)
        .map(|e| (e.handle, e))
        .collect();
    let capa_de: std::collections::HashMap<u64, u32> = doc
        .capas
        .iter()
        .enumerate()
        .filter(|(_, c)| c.handle != 0)
        .map(|(i, c)| (c.handle, i as u32))
        .collect();
    for (k, e) in papel.entidades.iter().enumerate() {
        let Forma::Ventana(v) = &e.forma else {
            continue;
        };
        if Some(k) == general || e.invisible {
            continue;
        }
        let Some(m) = matriz_de_ventana(v) else {
            continue;
        };
        // Su capa inutilizada: no enseña nada; apagada, enseña el modelo pero no su marco.
        if doc.capas.get(e.capa as usize).is_some_and(|l| l.congelada) {
            continue;
        }
        let recortada = (v.recorte != 0)
            .then(|| por_handle.get(&v.recorte).and_then(|r| contorno(r)))
            .flatten();
        let r = match &recortada {
            Some(c) => Recorte::nuevo(c),
            None => Recorte::nuevo(&marco(v)),
        };
        let Some(r) = r else { continue };
        sumar(r.caja());
        if recortada.is_none() && capa_imprime(doc, e.capa) {
            let mut c = marco(v).to_vec();
            c.push(c[0]);
            conv.constructor()
                .polilinea(&c, color_resuelto(doc, &e.color, e.capa, COLOR_7), None);
        }
        let Some(im) = i_modelo else { continue };
        let modelo = &doc.bloques[im];
        // La zona del modelo que cae en la ventana (en planta: la caja del recorte llevada atrás).
        let zona = zona_en_el_modelo(&m, r.caja());
        let fuera: HashSet<u32> = v
            .capas_congeladas
            .iter()
            .filter_map(|h| capa_de.get(h).copied())
            .collect();
        conv.constructor().recorte = Some(Box::new(r));
        conv.dibujar_con(&modelo.entidades, &modelo.cajas, zona, m, fuera, true);
        conv.constructor().recorte = None;
    }
    // La lámina: lo que cabe en ella es lo dibujado en el papel y en las ventanas.
    for (k, e) in papel.entidades.iter().enumerate() {
        if !matches!(e.forma, Forma::Ventana(_))
            && let Some(c) = papel.caja(k)
            && c.min[0] <= c.max[0]
        {
            sumar([c.min[0], c.min[1], c.max[0], c.max[1]]);
        }
    }
    if let Some(h) = lamina(&pres, contenido) {
        conv.constructor().polilinea(
            &[
                [h[0], h[1]],
                [h[2], h[1]],
                [h[2], h[3]],
                [h[0], h[3]],
                [h[0], h[1]],
            ],
            COLOR_DE_LA_LAMINA,
            None,
        );
    }
    Ok(conv.terminar_dibujado())
}

/// La caja del modelo que cae dentro de `caja` (en el papel), si la vista es en planta.
fn zona_en_el_modelo(m: &Afin, caja: [f64; 4]) -> Option<[f64; 4]> {
    // En planta la z del modelo no mueve nada en el papel.
    if m.m[0][2].abs() > 1e-12 || m.m[1][2].abs() > 1e-12 {
        return None;
    }
    let (a, b, c, d) = (m.m[0][0], m.m[0][1], m.m[1][0], m.m[1][1]);
    let det = a * d - b * c;
    if !(det.abs() > 0.0) {
        return None;
    }
    let atras = |x: f64, y: f64| {
        let (u, w) = (x - m.m[0][3], y - m.m[1][3]);
        [(d * u - b * w) / det, (-c * u + a * w) / det]
    };
    let mut z = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (x, y) in [
        (caja[0], caja[1]),
        (caja[2], caja[1]),
        (caja[2], caja[3]),
        (caja[0], caja[3]),
    ] {
        let p = atras(x, y);
        z = [
            z[0].min(p[0]),
            z[1].min(p[1]),
            z[2].max(p[0]),
            z[3].max(p[1]),
        ];
    }
    z.iter().all(|v| v.is_finite()).then_some(z)
}

/// Lee el plano y convierte su presentación `n` (con las presentaciones del plano en
/// [`Modelo::presentaciones`]). Bloquea: proceso aparte.
pub fn convertir_fichero(ruta: &std::path::Path, n: usize) -> Result<(Modelo, Cuentas), String> {
    let mut doc = crate::leer::leer(ruta)?;
    let lista = nombres(&doc);
    let (mut m, c) = convertir(&mut doc, n)?;
    m.presentaciones = lista;
    Ok((m, c))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ventana(
        centro: [f64; 2],
        ancho: f64,
        alto: f64,
        centro_vista: [f64; 2],
        alto_vista: f64,
        giro: f64,
    ) -> Ventana {
        Ventana {
            centro: [centro[0], centro[1], 0.0],
            ancho,
            alto,
            centro_vista,
            direccion: [0.0, 0.0, 1.0],
            alto_vista,
            giro,
            id: 2,
            ..Default::default()
        }
    }

    /// Las presentaciones de un plano de verdad (`PINDESK_PRESENTACION`): sus ventanas y lo que sale.
    #[test]
    #[ignore = "lee el plano de PINDESK_PRESENTACION"]
    fn lee_las_presentaciones_de_un_plano() {
        let ruta = std::env::var("PINDESK_PRESENTACION").unwrap();
        let mut doc = crate::leer::leer(std::path::Path::new(&ruta)).unwrap();
        for p in &doc.presentaciones {
            println!(
                "{:?} orden {} bloque {:?} papel {:?}",
                p.nombre, p.orden, p.bloque, p.papel
            );
            if let Some(b) = doc.bloque(&p.bloque) {
                println!(
                    "  {} entidades, la del papel: {:?}",
                    b.entidades.len(),
                    ventana_general(b)
                );
            }
        }
        let lista = con_contenido(&doc);
        println!(
            "con contenido: {:?}",
            lista.iter().map(|l| &l.0).collect::<Vec<_>>()
        );
        for n in 0..lista.len() {
            let t = std::time::Instant::now();
            let (m, c) = convertir(&mut doc, n).unwrap();
            println!(
                "{n}: {} vertices, {} letras, {} arcos, {} entidades en {:?}",
                m.vertices.len(),
                m.letras.len(),
                m.arcos.len(),
                c.entidades,
                t.elapsed()
            );
        }
    }

    /// Pares DXF (código, valor) a texto.
    fn dxf(pares: &[(i32, &str)]) -> String {
        pares.iter().map(|(c, v)| format!("{c}\n{v}\n")).collect()
    }

    /// **Un plano sintético con su cajetín** (19-nov-2026): el bloque `CAJETIN` (punto base 100,50; un
    /// marco de 821 x 574 con una casilla dentro y un relleno ancho) puesto en una presentación cuyo papel
    /// (A1 vertical girado, origen de impresión 0) AutoCAD enseña donde dicen sus límites, corridos del
    /// origen, como en los planos que se trazan por ventana: de -200,10 a 641,604. Y el mismo bloque en
    /// el modelo, girado y a escala.
    fn plano_con_cajetin() -> Dibujo {
        let mut s = String::new();
        s += &dxf(&[
            (0, "SECTION"),
            (2, "TABLES"),
            (0, "TABLE"),
            (2, "BLOCK_RECORD"),
        ]);
        for (h, n) in [
            ("1F", "*Model_Space"),
            ("20", "*Paper_Space"),
            ("21", "CAJETIN"),
        ] {
            s += &dxf(&[(0, "BLOCK_RECORD"), (5, h), (2, n)]);
        }
        s += &dxf(&[(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "BLOCKS")]);
        s += &dxf(&[
            (0, "BLOCK"),
            (5, "30"),
            (8, "0"),
            (2, "*Model_Space"),
            (70, "0"),
            (10, "0"),
            (20, "0"),
            (30, "0"),
            (0, "ENDBLK"),
        ]);
        s += &dxf(&[
            (0, "BLOCK"),
            (5, "31"),
            (8, "0"),
            (2, "*Paper_Space"),
            (70, "0"),
            (10, "0"),
            (20, "0"),
            (30, "0"),
            (0, "ENDBLK"),
        ]);
        s += &dxf(&[
            (0, "BLOCK"),
            (5, "32"),
            (8, "0"),
            (2, "CAJETIN"),
            (70, "0"),
            (10, "100"),
            (20, "50"),
            (30, "0"),
        ]);
        // El marco.
        s += &dxf(&[(0, "LWPOLYLINE"), (5, "40"), (8, "0"), (90, "4"), (70, "1")]);
        for (x, y) in [("100", "50"), ("921", "50"), ("921", "624"), ("100", "624")] {
            s += &dxf(&[(10, x), (20, y)]);
        }
        // Una casilla del membrete y su línea de en medio, que deben caer en el marco.
        s += &dxf(&[
            (0, "LINE"),
            (5, "41"),
            (8, "0"),
            (10, "821"),
            (20, "50"),
            (30, "0"),
            (11, "821"),
            (21, "624"),
            (31, "0"),
        ]);
        s += &dxf(&[
            (0, "LINE"),
            (5, "42"),
            (8, "0"),
            (10, "821"),
            (20, "150"),
            (30, "0"),
            (11, "921"),
            (21, "150"),
            (31, "0"),
        ]);
        // Una banda gris (polilínea con ancho) pegada a la casilla.
        s += &dxf(&[
            (0, "LWPOLYLINE"),
            (5, "43"),
            (8, "0"),
            (62, "8"),
            (90, "2"),
            (70, "0"),
            (43, "2"),
            (10, "821"),
            (20, "160"),
            (10, "921"),
            (20, "160"),
        ]);
        s += &dxf(&[(0, "ENDBLK")]);
        s += &dxf(&[(0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")]);
        // En el papel: su ventana (la nº 1) y el cajetín, con su punto base en el borde del marco.
        s += &dxf(&[
            (0, "VIEWPORT"),
            (5, "50"),
            (67, "1"),
            (8, "0"),
            (10, "220.5"),
            (20, "307"),
            (30, "0"),
            (40, "841"),
            (41, "594"),
            (68, "1"),
            (69, "1"),
            (12, "220.5"),
            (22, "307"),
            (45, "594"),
        ]);
        s += &dxf(&[
            (0, "INSERT"),
            (5, "51"),
            (67, "1"),
            (8, "0"),
            (2, "CAJETIN"),
            (10, "-190"),
            (20, "20"),
            (30, "0"),
        ]);
        // En el modelo: el mismo bloque, a escala 2 y girado 90 grados en (1000, 2000).
        s += &dxf(&[
            (0, "INSERT"),
            (5, "52"),
            (8, "0"),
            (2, "CAJETIN"),
            (10, "1000"),
            (20, "2000"),
            (30, "0"),
            (41, "2"),
            (42, "2"),
            (43, "2"),
            (50, "90"),
        ]);
        s += &dxf(&[(0, "ENDSEC"), (0, "SECTION"), (2, "OBJECTS")]);
        s += &dxf(&[
            (0, "LAYOUT"),
            (5, "60"),
            (100, "AcDbPlotSettings"),
            (1, ""),
            (40, "0"),
            (41, "0"),
            (42, "0"),
            (43, "0"),
            (44, "594"),
            (45, "841"),
            (46, "0"),
            (47, "0"),
            (72, "1"),
            (73, "1"),
            (100, "AcDbLayout"),
            (1, "A1"),
            (71, "1"),
            (10, "-200"),
            (20, "10"),
            (11, "641"),
            (21, "604"),
            (330, "20"),
        ]);
        s += &dxf(&[(0, "ENDSEC"), (0, "EOF")]);
        lector_cad::leer(s.as_bytes(), &crate::leer::opciones()).unwrap()
    }

    /// Los puntos (en el plano) de las rayas y rellenos de `m` de un color, o de los que no son de él.
    fn puntos(m: &Modelo, color: u32, de_ese: bool) -> Vec<[f64; 2]> {
        m.vertices
            .iter()
            .filter(|v| (v.color == color) == de_ese)
            .map(|v| [v.x as f64 + m.origen[0], v.y as f64 + m.origen[1]])
            .collect()
    }

    fn caja(p: &[[f64; 2]]) -> [f64; 4] {
        p.iter()
            .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |c, q| {
                [
                    c[0].min(q[0]),
                    c[1].min(q[1]),
                    c[2].max(q[0]),
                    c[3].max(q[1]),
                ]
            })
    }

    fn cerca(a: [f64; 4], b: [f64; 4], tol: f64) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
    }

    #[test]
    fn la_lamina_cae_en_los_limites_y_el_cajetin_dentro_de_ella() {
        let mut doc = plano_con_cajetin();
        let p = doc
            .presentaciones
            .iter()
            .find(|p| p.nombre == "A1")
            .unwrap();
        assert_eq!(p.papel.map(|p| p.giro), Some(1));
        assert_eq!(con_contenido(&doc).len(), 1);
        let (m, _) = convertir(&mut doc, 0).unwrap();
        // La lámina: el papel donde lo enseña AutoCAD (los límites), no en el origen de impresión
        // (0,0 a 841,594: su borde izquierdo cruzaba el cajetín y el de abajo caía 20 mm por debajo del marco).
        let lamina = caja(&puntos(&m, COLOR_DE_LA_LAMINA, true));
        assert!(
            cerca(lamina, [-200.0, 10.0, 641.0, 604.0], 1e-3),
            "{lamina:?}"
        );
        // El cajetín, con su punto base restado: el marco de -190,20 a 631,594, a 10 mm del borde del papel.
        let cajetin = caja(&puntos(&m, COLOR_DE_LA_LAMINA, false));
        assert!(
            cerca(cajetin, [-190.0, 20.0, 631.0, 594.0], 1e-3),
            "{cajetin:?}"
        );
        // La casilla, en su sitio: su raya vertical en x = 531 de abajo arriba del marco.
        let v: Vec<[f64; 2]> = puntos(&m, COLOR_DE_LA_LAMINA, false)
            .into_iter()
            .filter(|q| (q[0] - 531.0).abs() < 1e-3)
            .collect();
        assert!(
            v.iter().any(|q| (q[1] - 20.0).abs() < 1e-3)
                && v.iter().any(|q| (q[1] - 594.0).abs() < 1e-3),
            "{v:?}"
        );
        // La banda gris (ancho 2) a lo largo de y = 130, de la casilla al marco.
        let banda = caja(&puntos(&m, crate::convertir::rgba(128, 128, 128), true));
        assert!(
            cerca(banda, [531.0, 129.0, 631.0, 131.0], 1e-3),
            "{banda:?}"
        );
    }

    #[test]
    fn sin_limites_que_midan_el_papel_la_lamina_sale_del_papel() {
        let mut p = Presentacion {
            lim_min: [0.0, 0.0],
            lim_max: [12.0, 9.0],
            papel: Some(lector_cad::modelo::Papel {
                ancho: 420.0,
                alto: 297.0,
                margenes: [5.0, 5.0, 5.0, 5.0],
                origen: [0.0, 0.0],
                unidades: 1,
                giro: 0,
            }),
            ..Default::default()
        };
        assert_eq!(
            lamina(&p, Some([10.0, 10.0, 50.0, 50.0])),
            Some([-5.0, -5.0, 415.0, 292.0])
        );
        // Con los del papel: ellos, también si el papel va girado.
        p.lim_min = [-10.0, -20.0];
        p.lim_max = [410.0, 277.0];
        assert_eq!(
            lamina(&p, Some([10.0, 10.0, 50.0, 50.0])),
            Some([-10.0, -20.0, 410.0, 277.0])
        );
    }

    #[test]
    fn el_cajetin_en_el_modelo_va_con_su_punto_base_su_escala_y_su_giro() {
        let doc = plano_con_cajetin();
        let (m, _) = Convertidor::nuevo(&doc).convertir();
        // Del bloque (x, y) al modelo: 1000,2000 + R(90)·2·((x, y) − (100, 50)).
        let al_modelo = |x: f64, y: f64| [1000.0 - 2.0 * (y - 50.0), 2000.0 + 2.0 * (x - 100.0)];
        let todo = puntos(&m, crate::convertir::rgba(128, 128, 128), false);
        let marco = caja(&todo);
        let (a, b) = (al_modelo(100.0, 50.0), al_modelo(921.0, 624.0));
        assert!(cerca(marco, [b[0], a[1], a[0], b[1]], 1e-3), "{marco:?}");
        // La raya de la casilla, entera en su sitio.
        for (x, y) in [(821.0, 50.0), (821.0, 624.0), (921.0, 150.0)] {
            let q = al_modelo(x, y);
            assert!(
                todo.iter()
                    .any(|p| (p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3),
                "{q:?}"
            );
        }
        // La banda: ancho 2 del bloque, 4 en el modelo, a lo largo de x del bloque (y del modelo).
        let banda = caja(&puntos(&m, crate::convertir::rgba(128, 128, 128), true));
        let (c, d) = (al_modelo(821.0, 160.0), al_modelo(921.0, 160.0));
        assert!(
            cerca(banda, [c[0] - 2.0, c[1], d[0] + 2.0, d[1]], 1e-3),
            "{banda:?}"
        );
    }

    #[test]
    fn la_ventana_lleva_el_centro_de_la_vista_al_suyo_con_su_escala() {
        // Un 1:100 (papel en mm, modelo en m: 100 mm de ventana enseñan 10 m).
        let v = ventana([150.0, 100.0], 200.0, 100.0, [50.0, 20.0], 10.0, 0.0);
        let m = matriz_de_ventana(&v).unwrap();
        let p = m.punto(50.0, 20.0, 0.0);
        assert!((p[0] - 150.0).abs() < 1e-9 && (p[1] - 100.0).abs() < 1e-9);
        let q = m.punto(51.0, 20.0, 0.0);
        assert!((q[0] - 160.0).abs() < 1e-9);
    }

    #[test]
    fn el_menu_y_la_lista_eligen_la_presentacion() {
        // «Modelo» y dos presentaciones, desde el id 300.
        assert_eq!(del_menu(300, 300, 2), Some(None));
        assert_eq!(del_menu(301, 300, 2), Some(Some(0)));
        assert_eq!(del_menu(302, 300, 2), Some(Some(1)));
        // Caso negativo: lo de fuera del menú no es de él.
        assert_eq!(del_menu(303, 300, 2), None);
        assert_eq!(del_menu(7, 300, 2), None);
        // Ctrl+RePág y Ctrl+AvPág: «Modelo» va antes de la primera; de los bordes no se sale.
        assert_eq!(de_al_lado(None, 2, 1), Some(Some(0)));
        assert_eq!(de_al_lado(Some(0), 2, -1), Some(None));
        assert_eq!(de_al_lado(Some(1), 2, 1), None);
        assert_eq!(de_al_lado(None, 2, -1), None);
        assert_eq!(de_al_lado(None, 0, 1), None);
        let lista = vec!["A1".to_string(), "Lámina 2".to_string()];
        assert_eq!(buscar(&lista, 1, "Lámina 2"), Some(1));
        // Se movió en el PC: por su nombre.
        assert_eq!(buscar(&lista, 0, "Lámina 2"), Some(1));
        assert_eq!(buscar(&lista, 1, "Ya no"), None);
        // Lo de al lado del plano va y vuelve, sin saltos de renglón en los nombres.
        let t = en_texto(&["A1".into(), "Con\nsalto".into()]);
        assert_eq!(t, "A1\nCon salto\n");
        assert_eq!(de_texto(&t), vec!["A1", "Con salto"]);
        assert_eq!(de_texto("\r\n\n"), Vec::<String>::new());
        // La huella: la de Android (`claveDe`, FNV-1a de los bytes UTF-8), 12 cifras, distinta
        // para otro nombre: lo anotado en una presentación viaja con el mismo fichero.
        assert_eq!(huella("Lámina 1"), "4df29a285ebe");
        assert_eq!(huella("Lámina 1"), huella("Lámina 1"));
        assert_ne!(huella("Lámina 1"), huella("Lámina 2"));
    }

    #[test]
    fn una_vista_en_otra_direccion_se_proyecta_y_sin_medidas_no_hay_matriz() {
        // Mirando desde el frente (dirección -Y): la x del modelo sigue a la derecha y su z sube.
        let mut v = ventana([0.0, 0.0], 10.0, 10.0, [0.0, 0.0], 10.0, 0.0);
        v.direccion = [0.0, -1.0, 0.0];
        let m = matriz_de_ventana(&v).unwrap();
        let p = m.punto(1.0, 0.0, 0.0);
        assert!((p[0] - 1.0).abs() < 1e-9 && p[1].abs() < 1e-9, "{p:?}");
        let q = m.punto(0.0, 0.0, 1.0);
        assert!(q[0].abs() < 1e-9 && (q[1] - 1.0).abs() < 1e-9, "{q:?}");
        // Apagada o sin alto de vista: nada.
        let mut apagada = ventana([0.0, 0.0], 10.0, 10.0, [0.0, 0.0], 10.0, 0.0);
        apagada.estado = 0x20000;
        assert!(matriz_de_ventana(&apagada).is_none());
        assert!(
            matriz_de_ventana(&ventana([0.0, 0.0], 10.0, 10.0, [0.0, 0.0], 0.0, 0.0)).is_none()
        );
    }

    #[test]
    fn la_zona_del_modelo_es_la_del_recorte_llevada_atras() {
        // 1:100 sin giro: 100 x 100 de papel en (150, 100) enseñan 10 x 10 alrededor de (50, 20).
        let v = ventana([150.0, 100.0], 100.0, 100.0, [50.0, 20.0], 10.0, 0.0);
        let m = matriz_de_ventana(&v).unwrap();
        let z = zona_en_el_modelo(&m, [100.0, 50.0, 200.0, 150.0]).unwrap();
        for (a, b) in z.iter().zip([45.0, 15.0, 55.0, 25.0]) {
            assert!((a - b).abs() < 1e-9, "{z:?}");
        }
        // Fuera de planta no se sabe: se dibuja todo.
        let mut f = v.clone();
        f.direccion = [1.0, 0.0, 0.0];
        assert!(zona_en_el_modelo(&matriz_de_ventana(&f).unwrap(), [0.0, 0.0, 1.0, 1.0]).is_none());
    }

    #[test]
    fn la_lamina_es_la_del_papel_girado_o_la_de_los_limites() {
        let mut p = Presentacion {
            lim_min: [0.0, 0.0],
            lim_max: [420.0, 297.0],
            ..Default::default()
        };
        // Sin papel: los límites.
        assert_eq!(lamina(&p, None), Some([0.0, 0.0, 420.0, 297.0]));
        // Un A4 en pulgadas, girado 90°: alto por ancho, con sus márgenes y su origen.
        p.papel = Some(lector_cad::modelo::Papel {
            ancho: 210.0,
            alto: 297.0,
            margenes: [5.0, 6.0, 7.0, 8.0],
            origen: [0.0, 0.0],
            unidades: 0,
            giro: 1,
        });
        let h = lamina(&p, Some([1.0, 1.0, 2.0, 2.0])).unwrap();
        let k = 1.0 / 25.4;
        assert!(
            (h[0] + 6.0 * k).abs() < 1e-9 && (h[1] + 7.0 * k).abs() < 1e-9,
            "{h:?}"
        );
        assert!((h[2] - h[0] - 297.0 * k).abs() < 1e-9 && (h[3] - h[1] - 210.0 * k).abs() < 1e-9);
        // Lo dibujado del todo fuera del papel: el papel miente, los límites no.
        assert_eq!(
            lamina(&p, Some([300.0, 200.0, 400.0, 250.0])),
            Some([0.0, 0.0, 420.0, 297.0])
        );
    }

    #[test]
    fn el_giro_de_la_vista_gira_el_modelo_contra_reloj() {
        let v = ventana(
            [0.0, 0.0],
            10.0,
            10.0,
            [0.0, 0.0],
            10.0,
            std::f64::consts::FRAC_PI_2,
        );
        let m = matriz_de_ventana(&v).unwrap();
        // El eje x del modelo sale hacia arriba en el papel.
        let p = m.punto(1.0, 0.0, 0.0);
        assert!(p[0].abs() < 1e-9 && (p[1] - 1.0).abs() < 1e-9, "{p:?}");
    }
}
