//! lrvt-dump: volcado de archivos de Revit con lector-rvt.
//!
//! ```text
//! lrvt-dump resumen <archivo>                 nivel 1 en JSON
//! lrvt-dump flujos <archivo>                  los flujos del contenedor
//! lrvt-dump miniatura <archivo> <salida.png>  la miniatura
//! lrvt-dump particiones <archivo>             el indice de las particiones
//! lrvt-dump elementos <archivo>               Global/ElemTable
//! lrvt-dump esquema <archivo>                 las clases de Formats/Latest, con sus campos
//! lrvt-dump clase <archivo> <Clase>           una clase y sus bases, campo a campo
//! lrvt-dump niveles <archivo>                 los niveles con su cota (heuristica de la fase 1)
//! lrvt-dump subproyectos <archivo>            los nombres de Global/PartitionTable
//! lrvt-dump modelo <archivo>                  el modelo entero en JSON (elementos, vistas, materiales...)
//! lrvt-dump geometria <archivo> [salida.lrvm] [detalle 0|1|2]   triangulos y cajas por categoria; el bufer LRVM
//! lrvt-dump ifc <archivo> <salida.ifc>        el IFC4
//! lrvt-dump elemento <archivo> <id> [--todo]  los registros de un elemento leidos con el esquema, en arbol
//! lrvt-dump registros <archivo>               cabeceras, cuerpos y documentos de cada particion
//! lrvt-dump registro|traza <archivo> <id> [n] un registro en hexadecimal o leido campo a campo
//! lrvt-dump objeto <archivo> <flujo> <hex>    un objeto leido desde un desplazamiento (su etiqueta alli)
//! lrvt-dump clases <archivo>                  cuantos cuerpos de cada clase
//! lrvt-dump nodos2d <archivo>                 que nodos llevan los graficos, por clase y categoria
//! lrvt-dump censo <archivo>... [--detalle]    cuantos objetos se leen enteros con el esquema
//! lrvt-dump hex <archivo> <flujo> [n]         los primeros n bytes guardados
//! lrvt-dump inflar <archivo> <flujo> [n]      los primeros n bytes descomprimidos
//! lrvt-dump trozo <archivo> <flujo> <hex> [n] n bytes descomprimidos desde un desplazamiento
//! lrvt-dump volcar <archivo> <flujo> <salida> el flujo descomprimido a un archivo
//! lrvt-dump buscar <archivo> <texto> [antes]  un texto UTF-16 en los flujos descomprimidos
//! lrvt-dump normalizado <carpeta|archivo>...  en el esquema del oraculo (verificacion/)
//! lrvt-dump comparar <oraculo.json> [--detalle]   tasa de aciertos contra rvt-rs
//! lrvt-dump tiempos [--repeticiones N] <carpeta|archivo>...
//! ```
//!
//! `LRVT_HILOS=n` cambia cuantas particiones se leen a la vez; `LRVT_MEMORIA=1`
//! imprime el pico de memoria; `LRVT_CAJAS_JSON=ruta` (con `geometria`) escribe
//! la caja de cada elemento teselado.

mod comparar;
mod explorar;

use lector_rvt::Revit;
use std::path::Path;
use std::process::ExitCode;

fn hex(b: &[u8]) {
    for (i, c) in b.chunks(16).enumerate() {
        let h: Vec<String> = c.iter().map(|x| format!("{x:02x}")).collect();
        let a: String = c
            .iter()
            .map(|&x| {
                if (32..127).contains(&x) {
                    x as char
                } else {
                    '.'
                }
            })
            .collect();
        println!("{:06x}  {:<48} {a}", i * 16, h.join(" "));
    }
}

fn json<T: serde::Serialize>(v: &T) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

fn abrir(ruta: &str) -> Result<Revit, String> {
    // LRVT_HILOS=n: cuantas particiones a la vez (memoria contra tiempo).
    let mut l = lector_rvt::Limites::default();
    if let Some(n) = std::env::var("LRVT_HILOS")
        .ok()
        .and_then(|x| x.parse().ok())
    {
        l.hilos = n;
    }
    Revit::abrir_archivo_con(Path::new(ruta), l).map_err(|e| format!("{ruta}: {e}"))
}

fn correr(a: &[String]) -> Result<(), String> {
    let orden = a.get(1).map(String::as_str).unwrap_or("");
    let arg = |i: usize| {
        a.get(i)
            .cloned()
            .ok_or_else(|| "faltan argumentos (ver --ayuda)".to_string())
    };
    let num = |i: usize, d: usize| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    match orden {
        "resumen" => json(&abrir(&arg(2)?)?.resumen()),
        "flujos" => {
            for f in abrir(&arg(2)?)?.flujos() {
                println!("{:>12} {}", f.tam, f.ruta);
            }
        }
        "miniatura" => {
            let r = abrir(&arg(2)?)?;
            let m = r
                .miniatura()
                .map_err(|e| e.to_string())?
                .ok_or("sin miniatura")?;
            std::fs::write(arg(3)?, &m.png).map_err(|e| e.to_string())?;
            eprintln!("{}x{} {} bytes", m.ancho, m.alto, m.png.len());
        }
        "particiones" => json(
            &abrir(&arg(2)?)?
                .indexar_particiones()
                .map_err(|e| e.to_string())?,
        ),
        "elementos" => json(&abrir(&arg(2)?)?.elementos().map_err(|e| e.to_string())?),
        "esquema" => json(&abrir(&arg(2)?)?.esquema().map_err(|e| e.to_string())?),
        "clase" => {
            let e = abrir(&arg(2)?)?.esquema().map_err(|e| e.to_string())?;
            let quiere = arg(3)?;
            let mut c = e.por_nombre(&quiere);
            while let Some(k) = c {
                println!(
                    "{} (etiqueta {}, version {})",
                    k.nombre, k.etiqueta, k.version
                );
                for f in &k.definicion {
                    println!(
                        "    {:<40} {}  {:?}",
                        f.nombre,
                        f.tipo.describir(&e),
                        f.tipo
                    );
                }
                c = k.base.and_then(|b| e.por_etiqueta(b));
            }
        }
        "niveles" => json(&abrir(&arg(2)?)?.niveles().map_err(|e| e.to_string())?),
        "subproyectos" => json(&abrir(&arg(2)?)?.subproyectos().map_err(|e| e.to_string())?),
        "hex" => {
            let d = abrir(&arg(2)?)?
                .leer_flujo(&arg(3)?)
                .map_err(|e| e.to_string())?;
            hex(&d[..d.len().min(num(4, 512))]);
        }
        "inflar" => {
            let d = abrir(&arg(2)?)?
                .inflar_flujo(&arg(3)?)
                .map_err(|e| e.to_string())?;
            println!("miembros {} bytes {}", d.fines.len(), d.datos.len());
            hex(&d.datos[..d.datos.len().min(num(4, 512))]);
        }
        "modelo" => {
            let t = std::time::Instant::now();
            let m = abrir(&arg(2)?)?.modelo().map_err(|e| e.to_string())?;
            eprintln!("modelo en {:.2} s", t.elapsed().as_secs_f64());
            json(&m);
        }
        "geometria" => {
            explorar::geometria(&abrir(&arg(2)?)?, a.get(3).map(String::as_str), num(4, 1))?
        }
        "ifc" => {
            let t = std::time::Instant::now();
            let (txt, res) = abrir(&arg(2)?)?
                .a_ifc(lector_rvt::geometria::Detalle::Medio)
                .map_err(|e| e.to_string())?;
            std::fs::write(arg(3)?, &txt).map_err(|e| e.to_string())?;
            eprintln!(
                "IFC en {:.2} s, {} bytes",
                t.elapsed().as_secs_f64(),
                txt.len()
            );
            json(&res);
        }
        "registros" => explorar::registros(&abrir(&arg(2)?)?)?,
        "registro" | "traza" => explorar::registro(
            &abrir(&arg(2)?)?,
            arg(3)?.parse().map_err(|_| "id")?,
            num(4, 4096),
            orden == "traza",
        )?,
        "elemento" => explorar::elemento(
            &abrir(&arg(2)?)?,
            arg(3)?.parse().map_err(|_| "id")?,
            a.iter().any(|x| x == "--todo"),
        )?,
        "clases" => explorar::clases(&abrir(&arg(2)?)?)?,
        "nodos2d" => explorar::nodos2d(&abrir(&arg(2)?)?)?,
        "censo" => {
            let mut b = 0;
            let mut t = 0;
            let detalle = a.iter().any(|x| x == "--detalle");
            for ruta in a[2..].iter().filter(|x| !x.starts_with("--")) {
                println!("## {ruta}");
                let (x, y) = explorar::censo(&abrir(ruta)?, detalle)?;
                b += x;
                t += y;
            }
            println!("TODO {b} / {t} {:.3}%", 100.0 * b as f64 / t.max(1) as f64);
        }
        "objeto" => {
            use lector_rvt::grafo::objeto;
            let r = abrir(&arg(2)?)?;
            let d = r.inflar_flujo(&arg(3)?).map_err(|e| e.to_string())?;
            let en = usize::from_str_radix(arg(4)?.trim_start_matches("0x"), 16)
                .map_err(|_| "desplazamiento en hexadecimal")?;
            let e = r.esquema().map_err(|e| e.to_string())?;
            let tag = u16::from_le_bytes([
                *d.datos.get(en).ok_or("fuera")?,
                *d.datos.get(en + 1).ok_or("fuera")?,
            ]);
            println!(
                "clase {tag} {:?}",
                e.por_etiqueta(tag).map(|c| c.nombre.clone())
            );
            let mut planos = objeto::Planos::para(&e);
            let mut l = objeto::Lector::nuevo(&d.datos, en + 2, &e, &mut planos);
            l.traza = Some(Vec::new());
            let res = l.leer(tag);
            for s in l.traza.take().unwrap_or_default() {
                println!("{s}");
            }
            match res {
                Ok(x) => {
                    println!("fin {:#x}", x.fin);
                    hex(&d.datos[x.fin..(x.fin + 64).min(d.datos.len())]);
                }
                Err(f) => {
                    println!("FALLO en {:#x}: {}", f.en, f.que);
                    hex(&d.datos[f.en.saturating_sub(32)..(f.en + 96).min(d.datos.len())]);
                }
            }
        }
        "trozo" => {
            let d = abrir(&arg(2)?)?
                .inflar_flujo(&arg(3)?)
                .map_err(|e| e.to_string())?;
            let desde = usize::from_str_radix(arg(4)?.trim_start_matches("0x"), 16)
                .map_err(|_| "desplazamiento en hexadecimal")?;
            let hasta = (desde + num(5, 512)).min(d.datos.len());
            hex(&d.datos[desde.min(hasta)..hasta]);
        }
        "volcar" => {
            let d = abrir(&arg(2)?)?
                .inflar_flujo(&arg(3)?)
                .map_err(|e| e.to_string())?;
            std::fs::write(arg(4)?, &d.datos).map_err(|e| e.to_string())?;
        }
        "buscar" => {
            let r = abrir(&arg(2)?)?;
            let quiere: Vec<u8> = arg(3)?
                .encode_utf16()
                .flat_map(|u| u.to_le_bytes())
                .collect();
            let antes = num(4, 96);
            for f in r.flujos().to_vec() {
                let Ok(d) = r.inflar_flujo(&f.ruta) else {
                    continue;
                };
                let t = d.datos;
                let mut i = 0;
                for _ in 0..5 {
                    let Some(p) = t[i..].windows(quiere.len()).position(|w| w == quiere) else {
                        break;
                    };
                    let p = i + p;
                    println!("== {} @ {p:#x}", f.ruta);
                    hex(&t[p.saturating_sub(antes)..(p + quiere.len() + 64).min(t.len())]);
                    i = p + 1;
                }
            }
        }
        "normalizado" => json(&comparar::normalizar_rutas(&a[2..])),
        "comparar" => comparar::comparar(&arg(2)?, a.iter().any(|x| x == "--detalle"))?,
        "tiempos" => comparar::tiempos(&a[2..]),
        _ => {
            eprintln!(
                "{}",
                include_str!("main.rs")
                    .lines()
                    .skip(2)
                    .take(28)
                    .map(|l| l.trim_start_matches("//! "))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            return Err("orden desconocida".into());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().collect();
    let r = correr(&a);
    // LRVT_MEMORIA=1: el pico de memoria del proceso (Linux), para las mediciones.
    if std::env::var_os("LRVT_MEMORIA").is_some()
        && let Some(kb) = comparar::pico_de_memoria_kb()
    {
        eprintln!("pico de memoria: {:.1} MB", kb as f64 / 1024.0);
    }
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lrvt-dump: {e}");
            ExitCode::FAILURE
        }
    }
}
