//! **Python para el asistente** ([`crate::PYTHON`], puerto de
//! `asistente/PythonDelTelefono.kt` de Android v0.180.0): Pyodide —CPython
//! compilado a WebAssembly— dentro de un navegador sin pantalla (WebView2 en
//! Windows, `WebView` en Android). Trae numpy, pandas, matplotlib, scipy,
//! Pillow, sympy… (se bajan la primera vez que un programa los importa y
//! quedan en la cache del navegador), y con `micropip` cualquier paquete de
//! Python puro (fpdf2, python-docx, openpyxl, ezdxf).
//!
//! **Encerrado como una pagina web**: sin acceso a los archivos del equipo
//! ni al resto de la app. Solo ve los archivos que el asistente le pasa (en
//! `entrada/`), y lo que el programa guarda en su carpeta vuelve al chat.
//!
//! Aqui esta lo que no depende del navegador: la [`PAGINA`] que corre el
//! programa (la misma de Android, hablando por `chrome.webview`), el pedido
//! que se le manda ([`pedido`]), la respuesta que devuelve ([`leer`]) y lo
//! que se le cuenta al modelo ([`para_el_modelo`]). El navegador lo pone
//! `pindesk_web::python`.

use serde_json::{Value, json};

/// La version de Pyodide, la misma que Android.
pub const VERSION_PYODIDE: &str = "0.26.4";
/// De donde se baja (la primera vez, ~20 MB; luego, de la cache).
pub const CDN: &str = "https://cdn.jsdelivr.net/pyodide/v0.26.4/full/";
/// Lo mas que puede sumar lo creado (bytes): lo de mas se corta.
pub const MAX_SALIDA: usize = 25_000_000;
/// Lo mas que pueden sumar los archivos del chat que se le pasan (bytes).
pub const MAX_ENTRADA: u64 = 40_000_000;
/// Lo mas largo que puede ser el programa (letras).
pub const MAX_CODIGO: usize = 200_000;
/// Lo mas que se espera a un programa (la primera vez baja Python: hasta un
/// par de minutos).
pub const TOPE_SEGUNDOS: u64 = 240;
/// Cuanto se queda vivo el navegador de Python sin uso (Python ya cargado:
/// la segunda vez va al momento). Dos minutos (9-nov-2026; eran diez): un
/// WebView2 con Pyodide cargado son cientos de MB, y el asistente que corre
/// varios programas seguidos los corre dentro de ese rato.
pub const VIVO_SIN_USO_SEGUNDOS: u64 = 120;
/// Lo mismo en modo cuidadoso (4 GB o menos, o nivel Ligero).
pub const VIVO_SIN_USO_CUIDADOSO_SEGUNDOS: u64 = 60;

/// **La pagina que corre Python**: carga Pyodide del [`CDN`], recibe el
/// pedido por `chrome.webview` (un JSON de [`pedido`]), escribe las
/// entradas en `/trabajo/entrada`, instala los paquetes, corre el programa
/// en `/trabajo/salida` y devuelve lo impreso, el error y lo que dejo alli.
pub const PAGINA: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>PinDesk Python</title>
<script src="https://cdn.jsdelivr.net/pyodide/v0.26.4/full/pyodide.js"></script></head><body><script>
let py = null;
const a64 = (b) => { let s = ""; for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000)); return btoa(s); };
const de64 = (t) => Uint8Array.from(atob(t), (c) => c.charCodeAt(0));
const mandar = (o) => window.chrome.webview.postMessage(JSON.stringify(o));
async function correr(pedido) {
  let salida = "";
  try {
    const p = JSON.parse(pedido);
    if (!py) {
      if (typeof loadPyodide === "undefined") throw new Error("no se pudo bajar Python (¿sin internet?)");
      py = await loadPyodide({ indexURL: "https://cdn.jsdelivr.net/pyodide/v0.26.4/full/" });
      await py.loadPackage("micropip");
    }
    py.setStdout({ batched: (s) => { if (salida.length < 60000) salida += s + "\n"; } });
    py.setStderr({ batched: (s) => { if (salida.length < 60000) salida += s + "\n"; } });
    for (const d of ["/trabajo", "/trabajo/entrada", "/trabajo/salida"]) { try { py.FS.mkdir(d); } catch (e) {} }
    for (const n of py.FS.readdir("/trabajo/salida")) if (n !== "." && n !== "..") { try { py.FS.unlink("/trabajo/salida/" + n); } catch (e) {} }
    for (const f of p.entradas) py.FS.writeFile("/trabajo/entrada/" + f.nombre, de64(f.b64));
    if (p.paquetes.length) { const mp = py.pyimport("micropip"); await mp.install(p.paquetes); }
    await py.loadPackagesFromImports(p.codigo);
    py.runPython("import os, sys; os.environ['MPLBACKEND']='Agg'; os.chdir('/trabajo/salida'); sys.path.insert(0, '/trabajo/entrada')");
    let error = null;
    try { await py.runPythonAsync(p.codigo); } catch (e) { error = String(e && e.message ? e.message : e); }
    const archivos = [];
    let total = 0;
    for (const n of py.FS.readdir("/trabajo/salida")) {
      if (n === "." || n === "..") continue;
      const ruta = "/trabajo/salida/" + n;
      if (py.FS.isDir(py.FS.stat(ruta).mode)) continue;
      const b = py.FS.readFile(ruta);
      total += b.length;
      if (total > 25000000) { error = (error ? error + "\n" : "") + "Lo creado pasa de 25 MB: se cortó."; break; }
      archivos.push({ nombre: n, b64: a64(b) });
    }
    mandar({ salida, error, archivos });
  } catch (e) {
    mandar({ salida, error: "No se pudo preparar Python: " + String(e && e.message ? e.message : e), archivos: [] });
  }
}
window.chrome.webview.addEventListener("message", (e) => { correr(e.data); });
</script></body></html>"#;

/// Un archivo que entra o sale de Python.
#[derive(Debug, Clone, PartialEq)]
pub struct Archivo {
    pub nombre: String,
    pub bytes: Vec<u8>,
}

/// Lo que devolvio Python.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resultado {
    /// Lo impreso (stdout y stderr juntos, en su orden).
    pub salida: String,
    /// El error (el traceback), si fallo.
    pub error: Option<String>,
    /// Lo que guardo en su carpeta.
    pub archivos: Vec<Archivo>,
}

impl Resultado {
    /// Un fallo antes de llegar a correr (sin navegador, tiempo agotado).
    pub fn fallo(e: impl Into<String>) -> Resultado {
        Resultado {
            error: Some(e.into()),
            ..Resultado::default()
        }
    }
}

/// **Si es un nombre de paquete** para `micropip` (con version o extras):
/// lo demas («rm -rf /») no se instala.
pub fn paquete_valido(p: &str) -> bool {
    (1..=60).contains(&p.chars().count())
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-[]=<>!,".contains(c))
}

/// **El pedido para la pagina**: el programa, los paquetes y las entradas en
/// base64.
pub fn pedido(codigo: &str, entradas: &[Archivo], paquetes: &[String]) -> String {
    json!({
        "codigo": codigo,
        "paquetes": paquetes,
        "entradas": entradas
            .iter()
            .map(|e| json!({"nombre": e.nombre, "b64": crate::base64::codificar(&e.bytes)}))
            .collect::<Vec<_>>(),
    })
    .to_string()
}

/// **La respuesta de la pagina**, leida. Si no se entiende, un fallo que lo
/// dice.
pub fn leer(json: &str) -> Resultado {
    let Ok(Value::Object(o)) = serde_json::from_str::<Value>(json) else {
        return Resultado::fallo("Respuesta de Python ilegible");
    };
    let archivos = o
        .get("archivos")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(|a| {
                    Some(Archivo {
                        nombre: a.get("nombre")?.as_str()?.to_string(),
                        bytes: crate::base64::descodificar(a.get("b64")?.as_str()?)?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Resultado {
        salida: o
            .get("salida")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        error: o.get("error").and_then(Value::as_str).map(str::to_string),
        archivos,
    }
}

/// Lo que dice el tope de tiempo.
pub fn tardo_demasiado() -> String {
    format!(
        "Python tardó más de {TOPE_SEGUNDOS} s (¿un bucle sin fin, o sin internet para bajar Python la primera vez?)"
    )
}

/// Los ultimos `n` caracteres de `t`.
fn cola(t: &str, n: usize) -> &str {
    let total = t.chars().count();
    if total <= n {
        return t;
    }
    let i = t.char_indices().nth(total - n).map_or(0, |(i, _)| i);
    &t[i..]
}

/// **Lo que se le cuenta al modelo** (como Android): el error con su
/// traceback, lo impreso, los archivos que quedaron en el chat (`creados`:
/// nombre y bytes) y si va su captura. `Err` si fallo y no dejo nada: el
/// agente lo marca como error para que lo corrija.
pub fn para_el_modelo(
    r: &Resultado,
    creados: &[(String, usize)],
    captura: bool,
) -> Result<String, String> {
    let mut s = String::new();
    if let Some(e) = &r.error {
        s.push_str("ERROR de Python (corrige el programa y vuelve a llamar):\n");
        s.push_str(cola(e, 3500));
        s.push('\n');
    }
    if !r.salida.trim().is_empty() {
        s.push_str("Lo que imprimio:\n");
        s.extend(r.salida.chars().take(4000));
        s.push('\n');
    }
    if creados.is_empty() {
        s.push_str(
            "No guardo ningun archivo en la carpeta (si querias uno, guardalo con su nombre).",
        );
    } else {
        s.push_str("Archivos creados en el chat: ");
        s.push_str(
            &creados
                .iter()
                .map(|(n, b)| format!("{n} ({} KB)", crate::kb(*b)))
                .collect::<Vec<_>>()
                .join(", "),
        );
        s.push('.');
    }
    if captura {
        s.push_str(" Va adjunta una captura del primero: revisala.");
    }
    if r.error.is_some() && r.archivos.is_empty() {
        Err(s.trim_start_matches("ERROR ").to_string())
    } else {
        Ok(s)
    }
}

/// Lo que dice si faltan archivos del chat que el programa pidio.
pub fn faltan(nombres: &[String], lista: &str) -> String {
    format!("no encuentro en el chat: {}. {lista}", nombres.join(", "))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_pedido_y_la_respuesta_van_y_vuelven() {
        let p = pedido(
            "print(1)",
            &[Archivo {
                nombre: "datos.csv".into(),
                bytes: b"a,b\n1,2".to_vec(),
            }],
            &["fpdf2".into()],
        );
        let v: Value = serde_json::from_str(&p).unwrap();
        assert_eq!(v["codigo"], "print(1)");
        assert_eq!(v["paquetes"][0], "fpdf2");
        assert_eq!(v["entradas"][0]["nombre"], "datos.csv");
        assert_eq!(v["entradas"][0]["b64"], "YSxiCjEsMg==");
        let r = leer(
            r#"{"salida":"hola\n","error":null,"archivos":[{"nombre":"g.png","b64":"AQID"}]}"#,
        );
        assert_eq!(r.salida, "hola\n");
        assert_eq!(r.error, None);
        assert_eq!(
            r.archivos,
            vec![Archivo {
                nombre: "g.png".into(),
                bytes: vec![1, 2, 3]
            }]
        );
        assert_eq!(
            leer("no es json").error.as_deref(),
            Some("Respuesta de Python ilegible")
        );
    }

    #[test]
    fn los_paquetes_raros_no_pasan() {
        assert!(paquete_valido("fpdf2"));
        assert!(paquete_valido("python-docx==1.1.0"));
        assert!(paquete_valido("ezdxf[draw]"));
        assert!(!paquete_valido("rm -rf /"));
        assert!(!paquete_valido(""));
        assert!(!paquete_valido(&"a".repeat(61)));
    }

    #[test]
    fn lo_que_se_le_cuenta_al_modelo() {
        let bien = Resultado {
            salida: "total 42\n".into(),
            error: None,
            archivos: vec![Archivo {
                nombre: "g.png".into(),
                bytes: vec![0; 2048],
            }],
        };
        let t = para_el_modelo(&bien, &[("g.png".into(), 2048)], true).unwrap();
        assert!(t.starts_with("Lo que imprimio:\ntotal 42"), "{t}");
        assert!(
            t.contains("Archivos creados en el chat: g.png (3 KB)."),
            "{t}"
        );
        assert!(
            t.ends_with("Va adjunta una captura del primero: revisala."),
            "{t}"
        );
        let nada = para_el_modelo(&Resultado::default(), &[], false).unwrap();
        assert!(nada.starts_with("No guardo ningun archivo"), "{nada}");
        // Fallo sin nada creado: error, con el traceback para corregirlo.
        let mal = Resultado::fallo("Traceback...\nNameError: name 'x' is not defined");
        let e = para_el_modelo(&mal, &[], false).unwrap_err();
        assert!(e.starts_with("de Python (corrige"), "{e}");
        assert!(e.contains("NameError"), "{e}");
        // Fallo con algo creado: se cuenta como hecho, con el error dentro.
        let a_medias = Resultado {
            error: Some("ValueError".into()),
            ..bien
        };
        let t = para_el_modelo(&a_medias, &[("g.png".into(), 10)], false).unwrap();
        assert!(
            t.starts_with("ERROR de Python") && t.contains("g.png"),
            "{t}"
        );
        // Un traceback larguisimo: solo su cola, que es donde esta el error.
        let largo = Resultado::fallo(format!("{}FIN", "x".repeat(10_000)));
        let e = para_el_modelo(&largo, &[], false).unwrap_err();
        assert!(e.contains("FIN") && e.len() < 4000, "{}", e.len());
    }

    #[test]
    fn la_pagina_habla_por_chrome_webview_y_usa_la_version_de_android() {
        assert!(PAGINA.contains(CDN));
        assert!(CDN.contains(VERSION_PYODIDE));
        assert!(PAGINA.contains("chrome.webview.postMessage"));
        assert!(PAGINA.contains("addEventListener(\"message\""));
        assert!(PAGINA.contains("/trabajo/entrada"));
    }
}
