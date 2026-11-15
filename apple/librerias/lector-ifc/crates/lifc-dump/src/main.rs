//! `lifc-dump archivo.ifc`: lo que se lee de un IFC (cabecera, tipos, plantas, geometria).
//! `lifc-dump archivo.ifc --arbol`: la estructura espacial.
//! `lifc-dump archivo.ifc --elemento ID`: atributos, propiedades, tipo y material de un elemento.
//! `lifc-dump archivo.ifc --normalizado`: el JSON que se compara con otro lector.
//! `lifc-dump --comparar oraculo.json archivo.ifc...`: compara con el JSON de otro lector.
//! `lifc-dump --tiempos [--repeticiones N] [--hilos N] archivo|carpeta...`: cuanto tarda y cuanta memoria usa.

mod comparar;

use std::time::Instant;

use lector_ifc::{Modelo, Opciones};

fn uso() -> ! {
    eprintln!(
        "uso: lifc-dump archivo.ifc [--arbol | --elemento ID | --normalizado | --json-geometria]\n     \
         lifc-dump --comparar oraculo.json archivo.ifc...\n     \
         lifc-dump --tiempos [--repeticiones N] [--hilos N] archivo|carpeta..."
    );
    std::process::exit(2)
}

fn leer(ruta: &str) -> Vec<u8> {
    std::fs::read(ruta).unwrap_or_else(|e| {
        eprintln!("{ruta}: {e}");
        std::process::exit(1)
    })
}

fn abrir<'a>(ruta: &str, bytes: &'a [u8]) -> Modelo<'a> {
    Modelo::abrir_archivo(bytes).unwrap_or_else(|e| {
        eprintln!("{ruta}: {e}");
        std::process::exit(1)
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let valor = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let tiene = |k: &str| args.iter().any(|a| a == k);
    match args.first().map(String::as_str) {
        None => uso(),
        Some("--comparar") => {
            let Some(oraculo) = args.get(1) else { uso() };
            if let Err(e) = comparar::comparar(oraculo, &args[2..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("--tiempos") => {
            let rep = valor("--repeticiones")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1);
            let hilos = valor("--hilos").and_then(|v| v.parse().ok()).unwrap_or(0);
            let mut rutas = Vec::new();
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--repeticiones" || args[i] == "--hilos" {
                    i += 2;
                    continue;
                }
                rutas.push(args[i].clone());
                i += 1;
            }
            comparar::tiempos(&rutas, rep, hilos);
        }
        Some(ruta) => {
            let bytes = leer(ruta);
            let t0 = Instant::now();
            let m = abrir(ruta, &bytes);
            let t_abrir = t0.elapsed();
            if tiene("--arbol") {
                let e = m.estructura();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&e.raices).unwrap_or_default()
                );
                return;
            }
            if let Some(id) = valor("--elemento").and_then(|v| v.parse::<u32>().ok()) {
                elemento(&m, id);
                return;
            }
            if tiene("--normalizado") {
                let op = Opciones {
                    relativo_al_sitio: tiene("--sitio"),
                    ..Opciones::default()
                };
                let v = comparar::normalizado(&m, &op);
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                return;
            }
            if tiene("--json-geometria") {
                let (g, r) = m.geometria_completa(&Opciones::default());
                let v: Vec<serde_json::Value> = g
                    .iter()
                    .map(|g| {
                        serde_json::json!({
                            "id": g.id, "tipo": g.tipo, "nombre": g.nombre, "planta": g.planta,
                            "triangulos": g.triangulos, "caja": g.caja,
                            "instancias": g.instancias.iter().map(|i| serde_json::json!({
                                "malla": i.malla_id, "compartida": i.compartida, "color": i.color,
                                "matriz": i.matriz, "vertices": i.malla.vertices(),
                            })).collect::<Vec<_>>(),
                        })
                    })
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &serde_json::json!({"elementos": v, "resumen": r})
                    )
                    .unwrap_or_default()
                );
                return;
            }
            resumen(ruta, &m, t_abrir);
        }
    }
}

fn resumen(ruta: &str, m: &Modelo<'_>, t_abrir: std::time::Duration) {
    let c = m.cabecera();
    println!("{ruta}");
    println!(
        "  esquema {} ({:?}), {} entidades, abierto en {:.1} ms",
        m.esquema().nombre(),
        c.esquemas,
        m.num_entidades(),
        t_abrir.as_secs_f64() * 1000.0
    );
    println!("  origen: {} / {}", c.sistema_de_origen, c.preprocesador);
    let u = m.unidades();
    println!(
        "  unidades: longitud {} m, angulo {} rad",
        u.longitud, u.angulo
    );
    let (rotas, primera) = m.entidades_rotas();
    if rotas > 0 {
        println!("  entidades rotas: {rotas} (la primera: {primera:?})");
    }
    let productos: Vec<(&str, usize)> = m
        .conteo_por_tipo()
        .into_iter()
        .filter(|(t, _)| lector_ifc::esquema::es_producto(t))
        .collect();
    println!("  productos por tipo:");
    for (t, n) in productos.iter().take(25) {
        println!("    {n:7}  {t}");
    }
    let t = Instant::now();
    let e = m.estructura();
    println!(
        "  estructura en {:.1} ms; plantas:",
        t.elapsed().as_secs_f64() * 1000.0
    );
    for p in &e.plantas {
        let n = e.planta_de.values().filter(|&&x| x == p.id).count();
        println!(
            "    #{:<7} {:>8.3} m  {:<30} {n} elementos",
            p.id, p.cota, p.nombre
        );
    }
    let t = Instant::now();
    let r = m.geometria(&Opciones::default(), |_| {});
    println!(
        "  geometria en {:.1} ms: {} elementos ({} con mallas), {} triangulos, {} mallas ({} compartidas), {} instancias",
        t.elapsed().as_secs_f64() * 1000.0,
        r.elementos,
        r.con_geometria,
        r.triangulos,
        r.mallas,
        r.mallas_compartidas,
        r.instancias
    );
    println!(
        "  huecos restados {} (sin restar {}); triangulos repetidos quitados {}; lados cosidos {}",
        r.huecos_restados, r.huecos_sin_restar, r.triangulos_repetidos, r.lados_cosidos
    );
    if !r.sin_soporte.is_empty() {
        println!("  sin soporte: {:?}", r.sin_soporte);
    }
    if !r.avisos.is_empty() {
        println!("  avisos: {:?}", r.avisos);
    }
}

fn elemento(m: &Modelo<'_>, id: u32) {
    let Some((tipo, a)) = m.atributos(id) else {
        eprintln!("#{id} no existe");
        std::process::exit(1)
    };
    println!("#{id} = {tipo}");
    for (k, v) in a.iter().enumerate() {
        println!("  [{k}] {v:?}");
    }
    println!("planta: {:?}", m.planta_de(id));
    if let Some(t) = m.tipo_del_objeto(id) {
        println!("tipo: #{t} {:?} {:?}", m.tipo_de(t), m.nombre(t));
    }
    println!(
        "material: {}",
        serde_json::to_string_pretty(&m.material(id)).unwrap_or_default()
    );
    println!(
        "propiedades: {}",
        serde_json::to_string_pretty(&m.propiedades(id)).unwrap_or_default()
    );
}
