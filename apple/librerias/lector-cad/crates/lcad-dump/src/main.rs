//! `lcad-dump`: mira un plano con lector-cad.
//!
//! ```text
//! lcad-dump <plano>                    resumen legible
//! lcad-dump --json <plano>             el modelo entero en JSON
//! lcad-dump --resumen <plano>...       una linea JSON por plano (para comparar)
//! lcad-dump --comparar <oraculo.jsonl> <nuestro.jsonl>
//!                                      tasa de aciertos por version
//! lcad-dump --tiempo <veces> <plano>...  ms por lectura y por teselado
//! lcad-dump --teselar <plano>          trazos y puntos de cada nivel de detalle
//! lcad-dump --svg <plano> <salida.svg> [--tipos-de-linea]
//!                                      el teselado 2D (lo que se entrega para pintar) como SVG
//! lcad-dump --a-dxf <plano> <salida.dxf>  el plano como DXF R12
//! lcad-dump --memoria <plano>          pico de memoria tras leerlo (Linux)
//! lcad-dump --objetos <plano.dwg>...   cada objeto del DWG y lo leido (para investigar)
//! lcad-dump --sat <modelo.sat|.sab> [salida.obj]  tesela un SAT/SAB suelto
//! lcad-dump 3d <plano> <salida.obj|.gltf|.glb> [--nivel 0-3]
//!                                      el modelo 3D (solidos, MESH, espesores...)
//! ```
mod comparar;
mod exportar;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use lector_cad::teselar::{teselar, Niveles, OpcionesTeselado};
use lector_cad::{Color, Dibujo, Entidad, Forma, Opciones};
use serde_json::{json, Value};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("--json") => args.get(1).map(|a| json_entero(a)),
        Some("--resumen") => {
            for a in expandir(args.get(1..).unwrap_or(&[])) {
                println!("{}", resumen(&a));
            }
            Some(Ok(()))
        }
        Some("--comparar") => match (args.get(1), args.get(2)) {
            (Some(a), Some(b)) => Some(comparar::comparar(Path::new(a), Path::new(b))),
            _ => None,
        },
        Some("--tiempo") => args
            .get(1)
            .and_then(|n| n.parse::<usize>().ok())
            .map(|n| tiempos(n, args.get(2..).unwrap_or(&[]))),
        Some("--teselar") => args.get(1).map(|a| niveles(a)),
        Some("--svg") => match (args.get(1), args.get(2)) {
            (Some(a), Some(b)) => Some(svg(a, b, args.iter().any(|x| x == "--tipos-de-linea"))),
            _ => None,
        },
        Some("--a-dxf") => match (args.get(1), args.get(2)) {
            (Some(a), Some(b)) => Some(abrir(a).and_then(|d| {
                std::fs::write(b, lector_cad::escribir::a_dxf_r12(&d)).map_err(|e| e.to_string())
            })),
            _ => None,
        },
        // La memoria maxima del proceso tras leer un plano (Linux: VmHWM).
        Some("--memoria") => args.get(1).map(|a| {
            let antes = memoria_kb();
            let d = abrir(a)?;
            let despues = memoria_kb();
            println!(
                "{a}\t{} entidades\tpico {} KB (antes de leer {} KB)",
                d.modelo().len(),
                despues,
                antes
            );
            Ok(())
        }),
        Some("--objetos") => Some((|| {
            for a in expandir(args.get(1..).unwrap_or(&[])) {
                println!("== {}", a.display());
                let d = std::fs::read(&a).map_err(|e| e.to_string())?;
                match lector_cad::diagnostico_dwg(&d) {
                    Ok(l) => l.iter().for_each(|l| println!("{l}")),
                    Err(e) => println!("ERROR {e}"),
                }
            }
            Ok(())
        })()),
        Some("--acis-prueba") => args
            .get(1)
            .map(|a| acis_prueba(a, args.get(2).map(String::as_str))),
        Some("3d") => match (args.get(1), args.get(2)) {
            (Some(a), Some(b)) => {
                let nivel = args
                    .iter()
                    .position(|x| x == "--nivel")
                    .and_then(|i| args.get(i + 1))
                    .and_then(|n| n.parse::<u8>().ok())
                    .unwrap_or(2);
                Some(tres_d(a, b, nivel))
            }
            _ => None,
        },
        Some("--sat") => args
            .get(1)
            .map(|a| sat_suelto(a, args.get(2).map(String::as_str))),
        Some("--acds") => match (args.get(1), args.get(2)) {
            (Some(a), Some(b)) => Some((|| {
                let d = std::fs::read(a).map_err(|e| e.to_string())?;
                match lector_cad::diagnostico_acds(&d).map_err(|e| e.to_string())? {
                    Some(x) => std::fs::write(b, x).map_err(|e| e.to_string()),
                    None => Err("sin seccion AcDs".into()),
                }
            })()),
            _ => None,
        },
        Some("--acis") => match (args.get(1), args.get(2)) {
            (Some(a), Some(b)) => Some(volcar_acis(a, b)),
            _ => None,
        },
        Some(a) if !a.starts_with("--") => Some(legible(a)),
        _ => None,
    };
    match r {
        Some(Ok(())) => {}
        Some(Err(e)) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
        None => {
            eprintln!(
                "uso: lcad-dump <plano> | --json <plano> | --resumen <planos...> | \
                 --comparar <oraculo.jsonl> <nuestro.jsonl> | --tiempo <veces> <planos...> | --teselar <plano>"
            );
            std::process::exit(2);
        }
    }
}

/// El pico de memoria residente del proceso en KB (0 fuera de Linux).
fn memoria_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|n| n.parse().ok())
        })
        .unwrap_or(0)
}

/// Los ficheros de unas rutas (las carpetas, su contenido ordenado).
fn expandir(rutas: &[String]) -> Vec<std::path::PathBuf> {
    let mut r = Vec::new();
    for a in rutas {
        let p = Path::new(a);
        if p.is_dir() {
            let mut v: Vec<_> = std::fs::read_dir(p)
                .map(|d| d.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            v.sort();
            r.extend(v);
        } else {
            r.push(p.to_path_buf());
        }
    }
    r
}

fn abrir(ruta: &str) -> Result<Dibujo, String> {
    lector_cad::leer_archivo(
        Path::new(ruta),
        &Opciones {
            cajas: true,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())
}

fn legible(ruta: &str) -> Result<(), String> {
    let t = Instant::now();
    let d = abrir(ruta)?;
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    println!(
        "{ruta}: {:?} {} ({}), leido en {ms:.1} ms",
        d.formato,
        d.version.nombre(),
        d.version.codigo()
    );
    let c = &d.cabecera;
    println!(
        "  INSUNITS {}  EXTMIN {:?}  EXTMAX {:?}",
        c.insunits, c.ext_min, c.ext_max
    );
    println!(
        "  {} capas, {} tipos de linea, {} estilos, {} bloques, {} presentaciones",
        d.capas.len(),
        d.tipos_linea.len(),
        d.estilos_texto.len(),
        d.bloques.len(),
        d.presentaciones.len()
    );
    for (t, n) in d.cuenta_por_tipo() {
        println!("  {t:<14} {n}");
    }
    for a in d.avisos.iter().take(20) {
        println!("  aviso: {a}");
    }
    Ok(())
}

fn json_entero(ruta: &str) -> Result<(), String> {
    let d = abrir(ruta)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&d).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn r(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" {
        "0.00".into()
    } else {
        s
    }
}

/// La firma de una entidad para comparar con el oraculo (mismas reglas).
pub fn firma(e: &Entidad) -> Option<String> {
    Some(match &e.forma {
        Forma::Linea { a, b } => format!("LINE {} {} {} {}", r(a[0]), r(a[1]), r(b[0]), r(b[1])),
        Forma::Circulo { centro, radio, .. } => {
            format!("CIRCLE {} {} {}", r(centro[0]), r(centro[1]), r(*radio))
        }
        Forma::Arco { centro, radio, .. } => {
            format!("ARC {} {} {}", r(centro[0]), r(centro[1]), r(*radio))
        }
        Forma::Polilinea {
            tipo: lector_cad::TipoPolilinea::Ligera,
            vertices,
            ..
        } => {
            let v = vertices.first()?;
            format!("LWPOLYLINE {} {} {}", vertices.len(), r(v.p[0]), r(v.p[1]))
        }
        Forma::Punto { p, .. } => format!("POINT {} {}", r(p[0]), r(p[1])),
        Forma::Texto(t) => format!("TEXT {} {}", r(t.pos[0]), r(t.pos[1])),
        Forma::TextoM(t) => format!("MTEXT {} {}", r(t.pos[0]), r(t.pos[1])),
        Forma::Insercion(i) => format!(
            "INSERT {} {} {}",
            i.bloque.to_uppercase(),
            r(i.pos[0]),
            r(i.pos[1])
        ),
        Forma::Elipse(x) => format!(
            "ELLIPSE {} {} {} {}",
            r(x.centro[0]),
            r(x.centro[1]),
            r(x.eje[0]),
            r(x.eje[1])
        ),
        Forma::Spline(x) => format!("SPLINE {} {}", x.grado, x.control.len()),
        Forma::Sombreado(s) => format!("HATCH {} {}", s.patron.to_uppercase(), s.contornos.len()),
        Forma::Solido(x) => {
            format!("SOLID {} {}", r(x.esquinas[0][0]), r(x.esquinas[0][1]))
        }
        _ => return None,
    })
}

fn aci(c: Color) -> i64 {
    match c {
        Color::PorCapa => 256,
        Color::PorBloque => 0,
        Color::Indice(i) => i as i64,
        Color::Rgb(c) => -(c as i64) - 1000,
    }
}

fn resumen(ruta: &Path) -> Value {
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().to_string());
    let t = Instant::now();
    let d = match lector_cad::leer_archivo(
        ruta,
        &Opciones {
            cajas: true,
            ..Default::default()
        },
    ) {
        Ok(d) => d,
        Err(e) => return json!({"archivo": nombre, "error": e.to_string()}),
    };
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let mut tipos = BTreeMap::<String, usize>::new();
    let mut firmas = Vec::new();
    for e in d.modelo() {
        *tipos.entry(e.tipo().to_string()).or_default() += 1;
        if let Some(f) = firma(e) {
            firmas.push(f);
        }
    }
    firmas.sort();
    let mut capas = serde_json::Map::new();
    for c in &d.capas {
        capas.insert(
            c.nombre.clone(),
            json!({"color": aci(c.color), "apagada": !c.encendida, "congelada": c.congelada,
                   "grosor": c.grosor, "tipo_linea": c.tipo_linea}),
        );
    }
    let ext = match (d.cabecera.ext_min, d.cabecera.ext_max) {
        (Some(a), Some(b)) => json!([a[0], a[1], b[0], b[1]]),
        _ => json!(null),
    };
    json!({
        "archivo": nombre,
        "version": d.version.codigo(),
        "ms": ms,
        "tipos": tipos,
        "capas": capas,
        "bloques": d.bloques.len(),
        "extension": ext,
        "insunits": d.cabecera.insunits,
        "firmas": firmas,
        "avisos": d.avisos.len(),
    })
}

fn tiempos(n: usize, rutas: &[String]) -> Result<(), String> {
    for ruta in rutas {
        let datos = std::fs::read(ruta).map_err(|e| e.to_string())?;
        let t = Instant::now();
        let mut d = None;
        for _ in 0..n.max(1) {
            d = Some(
                lector_cad::leer(
                    &datos,
                    &Opciones {
                        cajas: true,
                        ..Default::default()
                    },
                )
                .map_err(|e| e.to_string())?,
            );
        }
        let leer_ms = t.elapsed().as_secs_f64() * 1000.0 / n.max(1) as f64;
        let Some(d) = d else { continue };
        let t = Instant::now();
        let mut puntos = 0;
        for _ in 0..n.max(1) {
            puntos = teselar(&d, &OpcionesTeselado::default()).puntos();
        }
        let tes_ms = t.elapsed().as_secs_f64() * 1000.0 / n.max(1) as f64;
        println!(
            "{ruta}\t{:.2} MB\tleer {leer_ms:.2} ms\tteselar {tes_ms:.2} ms\t{puntos} puntos",
            datos.len() as f64 / 1e6
        );
    }
    Ok(())
}

/// El teselado 2D como SVG: los trazos tal como se entregan (rayas,
/// rellenos por grupo con la regla par-impar, puntos) y la caja de cada
/// texto con su contenido.
fn svg(ruta: &str, salida: &str, tipos_de_linea: bool) -> Result<(), String> {
    use std::fmt::Write as _;
    let d = abrir(ruta)?;
    let o = OpcionesTeselado {
        tipos_de_linea,
        ..Default::default()
    };
    let t = teselar(&d, &o);
    let Some(c) = t.caja else {
        return Err("el plano no tiene nada que pintar".into());
    };
    let (w, h) = (c.ancho().max(1e-9), c.alto().max(1e-9));
    let k = 2000.0 / w.max(h);
    let x = |p: [f64; 2]| ((p[0] - c.min[0]) * k, (c.max[1] - p[1]) * k);
    let color = |c: u32| {
        if c == lector_cad::teselar::COLOR_7 {
            "#000000".to_string()
        } else {
            format!("#{:06x}", c & 0xff_ffff)
        }
    };
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"-10 -10 {:.0} {:.0}\">",
        w * k + 20.0,
        h * k + 20.0,
        w * k + 20.0,
        h * k + 20.0
    );
    s.push_str("<rect x=\"-10\" y=\"-10\" width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n");
    let mut i = 0;
    while let Some(tr) = t.trazos.get(i) {
        let e = t.estilo_de(tr);
        if e.relleno {
            // Los contornos de un mismo grupo, juntos (par-impar).
            let mut camino = String::new();
            let grupo = tr.grupo;
            while let Some(u) = t
                .trazos
                .get(i)
                .filter(|u| t.estilo_de(u).relleno && u.grupo == grupo)
            {
                for (n, p) in t.puntos_de(u).iter().enumerate() {
                    let (a, b) = x(*p);
                    let _ = write!(camino, "{}{a:.2},{b:.2} ", if n == 0 { "M" } else { "L" });
                }
                camino.push_str("Z ");
                i += 1;
            }
            let _ = writeln!(
                s,
                "<path d=\"{camino}\" fill=\"{}\" fill-rule=\"evenodd\"/>",
                color(e.color)
            );
            continue;
        }
        i += 1;
        if let [p] = t.puntos_de(tr) {
            let (a, b) = x(*p);
            let _ = writeln!(
                s,
                "<circle cx=\"{a:.2}\" cy=\"{b:.2}\" r=\"0.8\" fill=\"{}\"/>",
                color(e.color)
            );
            continue;
        }
        let mut pts = String::new();
        for p in t.puntos_de(tr) {
            let (a, b) = x(*p);
            let _ = write!(pts, "{a:.2},{b:.2} ");
        }
        let _ = writeln!(
            s,
            "<{} points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.6\"/>",
            if tr.cerrado { "polygon" } else { "polyline" },
            color(e.color)
        );
    }
    for tx in &t.textos {
        let (a, b) = x(tx.pos);
        let limpio: String = tx
            .texto
            .chars()
            .map(|c| {
                if matches!(c, '<' | '>' | '&' | '"') || c.is_control() {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        let _ = writeln!(
            s,
            "<text x=\"{a:.2}\" y=\"{b:.2}\" font-size=\"{:.2}\" fill=\"{}\" transform=\"rotate({:.3} {a:.2} {b:.2})\">{limpio}</text>",
            tx.alto * k,
            color(tx.color),
            -tx.giro.to_degrees()
        );
    }
    s.push_str("</svg>\n");
    println!(
        "{} trazos, {} puntos, {} textos",
        t.trazos.len(),
        t.puntos(),
        t.textos.len()
    );
    std::fs::write(salida, s).map_err(|e| e.to_string())
}

fn niveles(ruta: &str) -> Result<(), String> {
    let d = abrir(ruta)?;
    let t = Instant::now();
    let fino = teselar(&d, &OpcionesTeselado::default());
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let n = Niveles::nuevo(fino, 4);
    let ms_niveles = t.elapsed().as_secs_f64() * 1000.0;
    println!("teselado en {ms:.1} ms, niveles en {ms_niveles:.1} ms");
    for (i, t) in n.niveles.iter().enumerate() {
        println!(
            "  nivel {i}: tolerancia {:.4}, {} trazos, {} puntos, {} textos",
            t.tolerancia,
            t.trazos.len(),
            t.puntos(),
            t.textos.len()
        );
    }
    if let Some(t) = n.niveles.first() {
        let mut faltan: BTreeMap<&str, usize> = BTreeMap::new();
        for s in &t.sin_dibujar {
            *faltan.entry(s.as_str()).or_default() += 1;
        }
        for (s, k) in faltan.iter().take(20) {
            println!("  sin dibujar: {s} x{k}");
        }
    }
    Ok(())
}

/// Los datos ACIS de cada entidad a `<carpeta>/<handle>.sat|sab`.
fn volcar_acis(plano: &str, carpeta: &str) -> Result<(), String> {
    let d = abrir(plano)?;
    std::fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    let mut n = 0;
    for b in &d.bloques {
        for e in &b.entidades {
            if let Some(lector_cad::Geom3d::Acis(a)) = e.tres_d.as_deref() {
                let ext = if a.binario { "sab" } else { "sat" };
                let p = Path::new(carpeta).join(format!("{:X}_{}.{ext}", e.handle, e.tipo()));
                std::fs::write(p, &a.bytes).map_err(|e| e.to_string())?;
                n += 1;
            }
        }
    }
    println!("{n} modelos ACIS");
    Ok(())
}

/// Tesela cada modelo ACIS y dice si queda cerrado, su volumen y su area.
fn acis_prueba(plano: &str, obj: Option<&str>) -> Result<(), String> {
    use lector_cad::tres_d::{teselar_acis, Calidad, Malla};
    let d = abrir(plano)?;
    let c = Calidad {
        tolerancia: 0.0,
        angulo: 0.35,
        max_triangulos: 5_000_000,
    };
    let mut todo = Malla::default();
    let (mut n, mut cerrados, mut tris) = (0, 0, 0);
    let t0 = Instant::now();
    for b in &d.bloques {
        for e in &b.entidades {
            if let Some(lector_cad::Geom3d::Acis(a)) = e.tres_d.as_deref() {
                if let Ok(h) = std::env::var("LCAD_HANDLE") {
                    if format!("{:X}", e.handle) != h {
                        continue;
                    }
                }
                n += 1;
                let te = Instant::now();
                match teselar_acis(a, &c) {
                    Ok((m, inf)) => {
                        let (v, ar) = m.volumen_y_area();
                        let tam = m
                            .caja()
                            .map(|(a, b)| {
                                ((b[0] - a[0]).powi(2)
                                    + (b[1] - a[1]).powi(2)
                                    + (b[2] - a[2]).powi(2))
                                .sqrt()
                            })
                            .unwrap_or(1.0);
                        let abiertas = m.aristas_abiertas(tam * 1e-7);
                        if abiertas == 0 {
                            cerrados += 1;
                        }
                        tris += m.triangulos();
                        println!("{:X} {} caras {} exactas {} aprox {} fallidas {} tris {} abiertas {} vol {:.6} area {:.6} ms {:.1}", e.handle, e.tipo(), inf.caras, inf.exactas, inf.aproximadas, inf.fallidas, m.triangulos(), abiertas, v, ar, te.elapsed().as_secs_f64() * 1e3);
                        todo.unir(&m);
                    }
                    Err(x) => println!("{:X} {} ERROR {x}", e.handle, e.tipo()),
                }
            }
        }
    }
    println!(
        "{n} modelos, {cerrados} cerrados, {tris} triangulos, {:.1} ms",
        t0.elapsed().as_secs_f64() * 1e3
    );
    if let Some(o) = obj {
        let mut s = String::new();
        for p in &todo.posiciones {
            s.push_str(&format!("v {} {} {}\n", p[0], p[1], p[2]));
        }
        for p in &todo.normales {
            s.push_str(&format!("vn {} {} {}\n", p[0], p[1], p[2]));
        }
        for t in todo.indices.chunks_exact(3) {
            s.push_str(&format!(
                "f {0}//{0} {1}//{1} {2}//{2}\n",
                t[0] + 1,
                t[1] + 1,
                t[2] + 1
            ));
        }
        std::fs::write(o, s).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `lcad-dump 3d`: el modelo 3D y su resumen.
fn tres_d(plano: &str, salida: &str, nivel: u8) -> Result<(), String> {
    let d = abrir(plano)?;
    let t0 = Instant::now();
    let m = lector_cad::tres_d::modelo(&d, &lector_cad::tres_d::Opciones3d::nivel(nivel));
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut ejemplares = 0usize;
    let mut partes = 0usize;
    m.recorrer(&mut |_, _, _, _| partes += 1);
    for b in m.bloques.iter().chain(std::iter::once(&m.modelo)) {
        ejemplares += b.ejemplares.len();
    }
    println!(
        "{plano}: {} mallas, {} triangulos ({} partes colocadas, {} bloques, {} ejemplares) en {ms:.1} ms",
        m.mallas.len(),
        m.triangulos(),
        partes,
        m.bloques.len(),
        ejemplares
    );
    println!("  por tipo: {:?}", m.informe.por_tipo);
    println!(
        "  caras ACIS: {} exactas, {} aproximadas, {} fallidas; {} modelos ACIS rotos{}",
        m.informe.caras_exactas,
        m.informe.caras_aproximadas,
        m.informe.caras_fallidas,
        m.informe.acis_rotos,
        if m.informe.truncado { "; TRUNCADO" } else { "" }
    );
    if let Some((a, b)) = m.caja {
        println!("  caja {a:?} - {b:?}, {} m por unidad", m.metros_por_unidad);
    }
    exportar::escribir(&m, salida)
}

/// Un SAT (texto sin cifrar) o SAB suelto: lo tesela y dice como queda.
fn sat_suelto(ruta: &str, obj: Option<&str>) -> Result<(), String> {
    use lector_cad::tres_d::{teselar_acis, Calidad};
    let bytes = std::fs::read(ruta).map_err(|e| e.to_string())?;
    let d = lector_cad::DatosAcis {
        binario: lector_cad::acis::es_sab(&bytes),
        bytes,
    };
    let t0 = Instant::now();
    let c = Calidad {
        tolerancia: 0.0,
        angulo: 0.3,
        max_triangulos: 5_000_000,
    };
    let (m, inf) = teselar_acis(&d, &c).map_err(|e| e.to_string())?;
    let (v, a) = m.volumen_y_area();
    println!(
        "{ruta}: {} caras ({} exactas, {} aproximadas, {} fallidas), {} triangulos, {} aristas abiertas, volumen {v:.6}, area {a:.6}, {:.1} ms",
        inf.caras, inf.exactas, inf.aproximadas, inf.fallidas, m.triangulos(), m.aristas_abiertas(1e-9), t0.elapsed().as_secs_f64() * 1e3
    );
    if let Some(o) = obj {
        let mut s = String::new();
        for p in &m.posiciones {
            s.push_str(&format!("v {} {} {}\n", p[0], p[1], p[2]));
        }
        for t in m.indices.chunks_exact(3) {
            s.push_str(&format!("f {} {} {}\n", t[0] + 1, t[1] + 1, t[2] + 1));
        }
        std::fs::write(o, s).map_err(|e| e.to_string())?;
    }
    Ok(())
}
