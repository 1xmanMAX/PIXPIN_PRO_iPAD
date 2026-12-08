//! **La version nueva para Windows** (7-nov-2026), como `Actualizar.desde`
//! de Android.
//!
//! El servidor firma una sola version (`/v1/version`, el panel → Version).
//! La de Android va arriba (`versionCode`, `url` del APK, `sha256`...); la de
//! Windows, en un campo propio que Android no lee y por eso no le estorba:
//!
//! ```json
//! {"tipo": "version", "versionCode": 300, "url": "https://…/PixPin.apk", "sha256": "…",
//!  "windows": {"version": "0.2.0", "url": "https://…/PinDesk-Windows-x64.zip",
//!              "sha256": "<64 hex>", "tamano": 52000000, "notas": "…", "minimo": "0.1.0"}}
//! ```
//!
//! Sin `windows` (lo de hoy del panel), no hay version para Windows. El
//! cambio del panel que lo guarda se propone en docs/licencias.md.
//!
//! **Sin version del servidor, las releases de GitHub** (7-nov-2026, como
//! `Actualizar.deGithub` de Android v0.179.0), ver [`de_github`]: la edicion
//! restringida mira las publicadas del repositorio publico
//! [`REPO_PUBLICO`] (`PinDesk-Windows-x64.zip`); la completa, las
//! `-prueba` de este repositorio ([`REPO_DESARROLLO`], privado: sin token
//! GitHub contesta 404 y no hay version, ver docs/ramas.md).
//!
//! **El instalador antes que el ZIP** (16-nov-2026): si la release trae
//! tambien el instalador de un solo `.exe` ([`SETUP_PUBLICO`],
//! `apps/pindesk-instalador`) con su huella, se ofrece ese y se instala con
//! `/S` ([`guion_de_instalar_exe`]); si no, el ZIP de siempre. Las versiones
//! de antes solo miran el ZIP, asi que el ZIP se sigue publicando. Una
//! direccion del servidor que acabe en `.exe` se trata igual
//! ([`Nueva::es_instalador`]).

use serde_json::Value;

use crate::Edicion;

/// Una version mas nueva que la de este programa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nueva {
    pub version: String,
    /// Solo `https://`.
    pub url: String,
    /// La huella SHA-256 del ZIP, en hexadecimal minuscula.
    pub sha256: String,
    pub tamano: Option<u64>,
    pub notas: String,
    /// Esta version es mas vieja que la minima: hay que actualizar.
    pub obligatoria: bool,
}

impl Nueva {
    /// Si lo que se baja es el instalador (`PinDesk-Setup.exe`, se ejecuta
    /// con `/S`) y no el ZIP (se descomprime y se ejecuta su `Instalar.cmd`).
    pub fn es_instalador(&self) -> bool {
        let sin_query = self.url.split(['?', '#']).next().unwrap_or_default();
        sin_query.to_ascii_lowercase().ends_with(".exe")
    }
}

/// Los numeros de `0.12.3` (lo de despues de `-` o `+` no cuenta).
fn numeros(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let n: Option<Vec<u64>> = v.split('.').map(|p| p.parse().ok()).collect();
    n.filter(|n| !n.is_empty())
}

/// Si `a` es mas nueva que `b` (`0.10.0` > `0.9.9`). Una que no se lee no es
/// mas nueva.
pub fn mas_nueva(a: &str, b: &str) -> bool {
    match (numeros(a), numeros(b)) {
        (Some(mut x), Some(mut y)) => {
            let n = x.len().max(y.len());
            x.resize(n, 0);
            y.resize(n, 0);
            x > y
        }
        _ => false,
    }
}

/// Si el documento ya comprobado trae **la parte de Windows** (aunque no sea
/// mas nueva): entonces manda el servidor y no se miran las releases.
pub fn con_windows(v: &Value) -> bool {
    v.get("tipo").and_then(Value::as_str) == Some("version")
        && v.get("windows")
            .and_then(|w| w.get("version"))
            .and_then(Value::as_str)
            .is_some_and(|s| numeros(s).is_some())
}

/// **La version para Windows** del documento ya comprobado, si es mas nueva
/// que `actual`. Pura, para las pruebas.
pub fn desde(v: &Value, actual: &str) -> Option<Nueva> {
    if v.get("tipo")?.as_str()? != "version" {
        return None;
    }
    let w = v.get("windows")?;
    let version = w.get("version")?.as_str()?.trim().to_string();
    let url = w.get("url")?.as_str()?.trim().to_string();
    let sha256 = w.get("sha256")?.as_str()?.trim().to_ascii_lowercase();
    let huella_buena = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
    if !mas_nueva(&version, actual) || !url.starts_with("https://") || !huella_buena {
        return None;
    }
    let obligatoria = w
        .get("minimo")
        .and_then(Value::as_str)
        .is_some_and(|m| mas_nueva(m, actual));
    Some(Nueva {
        version,
        url,
        sha256,
        tamano: w.get("tamano").and_then(Value::as_u64),
        notas: w
            .get("notas")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        obligatoria,
    })
}

// ---------------------------------------------------------------------------
// Las releases de GitHub

/// El repositorio publico de PinDesk: solo las versiones publicadas de la
/// edicion restringida (las de Windows y las de Android, juntas).
pub const REPO_PUBLICO: &str = "1xmanMAX/PINDESK-";
/// Este repositorio (privado): las `v<version>-prueba` de la completa.
pub const REPO_DESARROLLO: &str = "1xmanMAX/PIXPIN_PRO_WINDOWS";
/// El ZIP de Windows en el repositorio publico (nombre fijo, `entrega.yml`).
pub const ZIP_PUBLICO: &str = "PinDesk-Windows-x64.zip";
/// El instalador de un solo `.exe` en el repositorio publico (nombre fijo,
/// `entrega.yml`): el que enlaza la web y el que se prefiere al actualizar.
pub const SETUP_PUBLICO: &str = "PinDesk-Windows-x64-Setup.exe";
/// Lo que hace obligatoria una release, en sus notas (como en Android).
pub const MARCA_OBLIGATORIA: &str = "[obligatoria]";

/// De donde salen las versiones de `edicion` en GitHub.
pub fn repo_de(edicion: Edicion) -> &'static str {
    match edicion {
        Edicion::Restringida => REPO_PUBLICO,
        Edicion::Completa => REPO_DESARROLLO,
    }
}

/// La direccion de la API con las ultimas releases de `edicion`.
pub fn url_de_releases(edicion: Edicion) -> String {
    format!(
        "https://api.github.com/repos/{}/releases?per_page=30",
        repo_de(edicion)
    )
}

/// Si `nombre` es el ZIP de Windows: en el publico, el de nombre fijo; en el
/// de desarrollo, `PinDesk-windows-x64-<version>-<commit>.zip`.
fn es_el_zip(nombre: &str, publicas: bool) -> bool {
    if publicas {
        return nombre == ZIP_PUBLICO;
    }
    let n = nombre.to_ascii_lowercase();
    n.starts_with("pindesk-windows-x64") && n.ends_with(".zip")
}

/// Si `nombre` es el instalador de Windows: en el publico, el de nombre
/// fijo; en el de desarrollo, `PinDesk-Setup.exe` (o `PinDesk-Setup-….exe`).
fn es_el_instalador(nombre: &str, publicas: bool) -> bool {
    if publicas {
        return nombre == SETUP_PUBLICO;
    }
    let n = nombre.to_ascii_lowercase();
    n.starts_with("pindesk-setup") && n.ends_with(".exe")
}

/// `sha256:ABC…` → `abc…`, solo si es una huella SHA-256 entera.
fn huella_de(digest: &str) -> Option<String> {
    let h = digest.trim().strip_prefix("sha256:")?.to_ascii_lowercase();
    (h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then_some(h)
}

/// Una release de la lista, si vale: su version (sin `v` ni sufijo) y su ZIP.
fn de_una_release(r: &Value, publicas: bool) -> Option<Nueva> {
    let tag = r.get("tag_name")?.as_str()?.trim();
    // En PINDESK- las de Windows van como `windows-v<version>` (las de
    // Android, `v<version>`): asi no comparten etiqueta y Android, que
    // salta las etiquetas con guion, ni las mira.
    let tag = tag.strip_prefix("windows-").unwrap_or(tag);
    let si = |k: &str| r.get(k).and_then(Value::as_bool).unwrap_or(false);
    if si("draft") {
        return None;
    }
    if publicas && (si("prerelease") || tag.contains('-')) {
        return None;
    }
    if !publicas && !tag.ends_with("-prueba") {
        return None;
    }
    let version = tag.trim_start_matches('v').split('-').next()?.to_string();
    numeros(&version)?;
    let assets = r.get("assets")?.as_array()?;
    // Un fichero de la release que vale: su direccion `https://`, su huella
    // y su tamano.
    let valido = |es: &dyn Fn(&str) -> bool| {
        assets.iter().find_map(|a| {
            let nombre = a.get("name").and_then(Value::as_str)?;
            if !es(nombre) {
                return None;
            }
            let url = a.get("browser_download_url")?.as_str()?.trim().to_string();
            let sha256 = huella_de(a.get("digest")?.as_str()?)?;
            url.starts_with("https://")
                .then(|| (url, sha256, a.get("size").and_then(Value::as_u64)))
        })
    };
    // El instalador si esta (y vale); si no, el ZIP de siempre.
    let (url, sha256, tamano) = valido(&|n| es_el_instalador(n, publicas))
        .or_else(|| valido(&|n| es_el_zip(n, publicas)))?;
    let notas = r.get("body").and_then(Value::as_str).unwrap_or_default();
    Some(Nueva {
        version,
        url,
        sha256,
        tamano,
        notas: notas
            .replace(MARCA_OBLIGATORIA, "")
            .trim()
            .chars()
            .take(1500)
            .collect(),
        obligatoria: notas.contains(MARCA_OBLIGATORIA),
    })
}

/// **La version nueva de una lista de releases de GitHub** (la respuesta de
/// [`url_de_releases`]), si hay una mas nueva que `actual`. Pura, para las
/// pruebas. Como `Actualizar.deGithub` de Android:
///
/// - `publicas` (la restringida, en [`REPO_PUBLICO`]): solo las publicadas
///   de verdad, `v<version>` sin borrador, prerelease ni sufijo; si no (la
///   completa), solo las `v<version>-prueba`.
/// - Tiene que traer **su ZIP con la huella SHA-256 que calcula GitHub**
///   (`digest`, `sha256:…`) y una direccion `https://`: sin ella no se
///   ofrece (la huella se comprueba al bajarla, como con el servidor).
/// - «[obligatoria]» en las notas la hace obligatoria (y se quita del texto).
///
/// Una diferencia con Android: el repositorio publico tiene tambien las
/// releases de Android (sin ZIP de Windows y con otros numeros), asi que no
/// se para en la primera: se queda con la mas nueva de las que traen el ZIP.
pub fn de_github(lista: &Value, actual: &str, publicas: bool) -> Option<Nueva> {
    lista
        .as_array()?
        .iter()
        .filter_map(|r| de_una_release(r, publicas))
        .filter(|n| mas_nueva(&n.version, actual))
        .reduce(|a, b| {
            if mas_nueva(&b.version, &a.version) {
                b
            } else {
                a
            }
        })
}

/// **Lo que queda tras preguntar** (Android `073fbc68`, 7-dic-2026): `None`
/// si nadie contesto (sin red, el servidor caido y GitHub sin contestar), y
/// entonces se queda la version nueva **ya vista** (`antes`): abrir PinDesk
/// sin conexion no esconde una actualizacion que ya se conocia. Si alguien
/// contesto, manda lo que dijo (tambien «no hay ninguna»).
pub fn tras_mirar(antes: Option<Nueva>, contestado: Option<Option<Nueva>>) -> Option<Nueva> {
    contestado.unwrap_or(antes)
}

/// Un texto entre comillas simples de PowerShell (`'` se escribe `''`).
fn ps(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// **El `.cmd` que instala la version bajada** (Windows), como pulsar
/// «Instalar» en Android: espera a que PinDesk (`pid`) se cierre del todo
/// —se le pide salir antes, para que guarde lo suyo—, descomprime el ZIP
/// (ya con su huella comprobada) en `carpeta` y ejecuta su `Instalar.cmd`,
/// que copia los `.exe` —y `lector_project.dll` con su licencia, su aviso y
/// sus fuentes (docs/lector-project.md)— a `%LOCALAPPDATA%\Programs\PinDesk`
/// y la abre otra vez. Los datos del usuario no se tocan. Puro, para
/// probarlo sin Windows.
pub fn guion_de_instalar(pid: u32, zip: &str, carpeta: &str) -> String {
    let orden = format!(
        "try {{ Wait-Process -Id {pid} -Timeout 120 -ErrorAction SilentlyContinue }} catch {{}}; \
         Remove-Item -Recurse -Force -LiteralPath {c} -ErrorAction SilentlyContinue; \
         Expand-Archive -LiteralPath {z} -DestinationPath {c} -Force",
        c = ps(carpeta),
        z = ps(zip),
    );
    let instalar = format!("{}\\Instalar.cmd", carpeta.trim_end_matches('\\'));
    [
        "@echo off".to_string(),
        "rem PinDesk: instala la actualizacion cuando PinDesk se cierra.".to_string(),
        format!("powershell -NoProfile -ExecutionPolicy Bypass -Command \"{orden}\""),
        format!("if not exist \"{instalar}\" exit /b 1"),
        format!("call \"{instalar}\""),
        String::new(),
    ]
    .join("\r\n")
}

/// **El `.cmd` que instala la version bajada cuando es el instalador**
/// (`PinDesk-Setup.exe`, ya con su huella comprobada): espera a que PinDesk
/// (`pid`) se cierre y lo ejecuta con `/S`, sin ventana. Hace lo mismo que
/// `Instalar.cmd` (cierra lo que quede, copia a
/// `%LOCALAPPDATA%\Programs\PinDesk`, migra lo de PixPin Max) y abre PinDesk
/// otra vez. Puro, para probarlo sin Windows.
pub fn guion_de_instalar_exe(pid: u32, exe: &str) -> String {
    let orden = format!(
        "try {{ Wait-Process -Id {pid} -Timeout 120 -ErrorAction SilentlyContinue }} catch {{}}"
    );
    [
        "@echo off".to_string(),
        "rem PinDesk: instala la actualizacion cuando PinDesk se cierra.".to_string(),
        format!("powershell -NoProfile -ExecutionPolicy Bypass -Command \"{orden}\""),
        format!("if not exist \"{exe}\" exit /b 1"),
        format!("\"{exe}\" /S"),
        String::new(),
    ]
    .join("\r\n")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn el_guion_espera_descomprime_e_instala() {
        let g = guion_de_instalar(
            4242,
            r"C:\Users\O'Neil\AppData\Local\Temp\PinDesk\PinDesk-0.2.0.zip",
            r"C:\Users\O'Neil\AppData\Local\Temp\PinDesk\v0.2.0\",
        );
        assert!(g.starts_with("@echo off\r\n"));
        assert!(g.contains("Wait-Process -Id 4242"));
        // La comilla del nombre, doblada para PowerShell.
        assert!(g.contains(
            r"-LiteralPath 'C:\Users\O''Neil\AppData\Local\Temp\PinDesk\PinDesk-0.2.0.zip'"
        ));
        assert!(
            g.contains(r#"call "C:\Users\O'Neil\AppData\Local\Temp\PinDesk\v0.2.0\Instalar.cmd""#)
        );
        assert!(g.find("Expand-Archive").unwrap() < g.find("call ").unwrap());
    }

    #[test]
    fn el_guion_del_instalador_espera_y_lo_lanza_sin_ventana() {
        let exe =
            r"C:\Users\O'Neil\AppData\Local\Temp\PinDesk-actualizacion\PinDesk-Setup-0.24.0.exe";
        let g = guion_de_instalar_exe(4242, exe);
        assert!(g.starts_with("@echo off\r\n"));
        assert!(g.contains("Wait-Process -Id 4242"));
        assert!(g.contains(&format!("\"{exe}\" /S")));
        assert!(g.find("Wait-Process").unwrap() < g.find(" /S").unwrap());
    }

    #[test]
    fn compara_versiones_como_numeros() {
        assert!(mas_nueva("0.10.0", "0.9.9"));
        assert!(mas_nueva("v1.0", "0.99.99"));
        assert!(mas_nueva("0.2.0", "0.1.9-restringida"));
        assert!(!mas_nueva("0.2.0", "0.2"));
        assert!(!mas_nueva("0.1.0", "0.2.0"));
        assert!(!mas_nueva("raro", "0.1.0"));
    }

    fn doc(w: Value) -> Value {
        json!({"tipo": "version", "versionCode": 300, "url": "https://x/a.apk", "sha256": "a".repeat(64), "windows": w})
    }

    #[test]
    fn con_la_parte_de_windows_manda_el_servidor_aunque_no_sea_nueva() {
        let w = json!({"version": "0.1.0", "url": "https://x/w.zip", "sha256": "b".repeat(64)});
        assert!(con_windows(&doc(w.clone())));
        // La de ahora: el servidor dice que no hay nada nuevo (GitHub no se mira).
        assert_eq!(desde(&doc(w), "0.1.0"), None);
        // Solo la de Android (lo de antes del panel), o `{"sin": true}`: GitHub.
        assert!(!con_windows(
            &json!({"tipo": "version", "versionCode": 300})
        ));
        assert!(!con_windows(&json!({"sin": true})));
        assert!(!con_windows(&doc(json!({"version": "raro"}))));
    }

    #[test]
    fn solo_si_es_mas_nueva_https_y_con_huella() {
        let w = json!({"version": "0.2.0", "url": "https://x/P.zip", "sha256": "B".repeat(64), "minimo": "0.1.5"});
        let n = desde(&doc(w.clone()), "0.1.0").unwrap();
        assert_eq!(n.sha256, "b".repeat(64));
        assert!(n.obligatoria);
        assert!(!desde(&doc(w.clone()), "0.1.6").unwrap().obligatoria);
        assert!(desde(&doc(w.clone()), "0.2.0").is_none());
        let mut http = w.clone();
        http["url"] = json!("http://x/P.zip");
        assert!(desde(&doc(http), "0.1.0").is_none());
        let mut corta = w;
        corta["sha256"] = json!("abc");
        assert!(desde(&doc(corta), "0.1.0").is_none());
    }

    // ------------------------------------------------- las releases de GitHub
    // (los casos de `ActualizarTest` de Android, con el ZIP de Windows)

    fn rel(tag: &str, pre: bool, digest: Option<&str>, notas: &str, zip: &str) -> Value {
        let mut a = json!({
            "name": zip, "size": 43_000_000,
            "browser_download_url": format!("https://github.com/1xmanMAX/PINDESK-/releases/download/{tag}/{zip}"),
        });
        if let Some(d) = digest {
            a["digest"] = json!(d);
        }
        json!({"tag_name": tag, "draft": false, "prerelease": pre, "body": notas, "assets": [a]})
    }

    fn huella_b() -> String {
        format!("sha256:{}", "b".repeat(64))
    }

    /// Una publica (`v…`) o con sufijo (`v…-prueba`) con su ZIP y su huella.
    fn buena(tag: &str) -> Value {
        let zip = if tag.contains('-') {
            "PinDesk-windows-x64-0.0.0-prueba-abc1234.zip"
        } else {
            ZIP_PUBLICO
        };
        rel(tag, tag.contains('-'), Some(&huella_b()), "Novedades", zip)
    }

    #[test]
    fn github_publicas_solo_las_publicadas_y_mas_nuevas() {
        let l = json!([
            buena("v0.180.0-prueba"),
            buena("v0.179.0"),
            buena("v0.178.0")
        ]);
        let n = de_github(&l, "0.178.0", true).unwrap();
        assert_eq!(n.version, "0.179.0");
        assert_eq!(n.sha256, "b".repeat(64));
        assert_eq!(n.notas, "Novedades");
        assert_eq!(n.tamano, Some(43_000_000));
        assert!(n.url.ends_with("/v0.179.0/PinDesk-Windows-x64.zip"));
        assert!(de_github(&l, "0.179.0", true).is_none());
        // La etiqueta de Windows en PINDESK- lleva `windows-` delante.
        let w = json!([rel(
            "windows-v0.20.0",
            false,
            Some(&huella_b()),
            "Novedades",
            "PinDesk-Windows-x64.zip"
        )]);
        assert_eq!(de_github(&w, "0.17.0", true).unwrap().version, "0.20.0");
        assert!(de_github(&l, "0.181.0", true).is_none());
        // La completa: las de prueba.
        assert_eq!(de_github(&l, "0.179.5", false).unwrap().version, "0.180.0");
        assert!(de_github(&l, "0.180.0", false).is_none());
    }

    #[test]
    fn github_sin_huella_no_se_ofrece_y_obligatoria_por_las_notas() {
        let sin = json!([rel("v0.179.0", false, None, "x", ZIP_PUBLICO)]);
        assert!(de_github(&sin, "0.178.0", true).is_none());
        let rota = json!([rel(
            "v0.179.0",
            false,
            Some("sha256:corta"),
            "x",
            ZIP_PUBLICO
        )]);
        assert!(de_github(&rota, "0.178.0", true).is_none());
        let md5 = format!("md5:{}", "b".repeat(64));
        let otra = json!([rel("v0.179.0", false, Some(&md5), "x", ZIP_PUBLICO)]);
        assert!(de_github(&otra, "0.178.0", true).is_none());
        let ob = json!([rel(
            "v0.179.0",
            false,
            Some(&huella_b()),
            "Arreglo importante [obligatoria]",
            ZIP_PUBLICO
        )]);
        let n = de_github(&ob, "0.178.0", true).unwrap();
        assert!(n.obligatoria);
        assert_eq!(n.notas, "Arreglo importante");
        let normal = de_github(&json!([buena("v0.179.0")]), "0.178.0", true).unwrap();
        assert!(!normal.obligatoria);
        assert!(mas_nueva("0.10.0", "0.9.9"));
        assert!(!mas_nueva("0.178.0", "0.178.0"));
    }

    #[test]
    fn github_las_etiquetas_con_sufijo_y_las_de_android() {
        // Las de Windows van por 0.17; en el mismo repositorio publico estan
        // las de Android (0.179, solo con su APK): no se ofrecen y no tapan
        // a la de Windows aunque vayan primero.
        let android = json!({"tag_name": "v0.179.0", "draft": false, "prerelease": false, "body": "",
            "assets": [{"name": "PinDesk-0.179.0.apk", "digest": huella_b(),
                        "browser_download_url": "https://github.com/1xmanMAX/PINDESK-/releases/download/v0.179.0/PinDesk-0.179.0.apk"}]});
        let l = json!([android, buena("v0.18.0"), buena("v0.17.0")]);
        assert_eq!(de_github(&l, "0.17.0", true).unwrap().version, "0.18.0");
        assert!(de_github(&l, "0.18.0", true).is_none());
        // Ni `-restringida` ni `-prueba` en el publico; un borrador, nunca.
        let mut borrador = buena("v0.20.0");
        borrador["draft"] = json!(true);
        let mut borrador_prueba = buena("v0.21.0-prueba");
        borrador_prueba["draft"] = json!(true);
        let l = json!([
            borrador,
            borrador_prueba,
            buena("v0.19.0-restringida"),
            buena("v0.19.0-prueba")
        ]);
        assert!(de_github(&l, "0.17.0", true).is_none());
        assert_eq!(de_github(&l, "0.17.0", false).unwrap().version, "0.19.0");
        // Sin el ZIP de nombre fijo, o por http, no.
        let l = json!([rel("v0.18.0", false, Some(&huella_b()), "", "otro.zip")]);
        assert!(de_github(&l, "0.17.0", true).is_none());
        let mut http = buena("v0.18.0");
        http["assets"][0]["browser_download_url"] = json!("http://x/PinDesk-Windows-x64.zip");
        assert!(de_github(&json!([http]), "0.17.0", true).is_none());
        // Lo que no es una lista (el `{"message": "Not Found"}` de un
        // repositorio privado sin token), nada.
        assert!(de_github(&json!({"message": "Not Found"}), "0.17.0", false).is_none());
        // Las versiones se comparan como numeros, con y sin sufijo.
        assert!(mas_nueva("v0.17.1-prueba", "0.17.0"));
        assert!(!mas_nueva("v0.17.0-restringida", "0.17.0"));
    }

    #[test]
    fn github_prefiere_el_instalador_al_zip() {
        let setup = |tag: &str, nombre: &str, digest: Option<&str>| {
            let mut a = json!({"name": nombre, "size": 41_000_000,
                "browser_download_url": format!("https://github.com/1xmanMAX/PINDESK-/releases/download/{tag}/{nombre}")});
            if let Some(d) = digest {
                a["digest"] = json!(d);
            }
            a
        };
        let publica = |tag: &str| rel(tag, false, Some(&huella_b()), "Novedades", ZIP_PUBLICO);
        // Con los dos: el instalador.
        let mut r = publica("windows-v0.24.0");
        r["assets"].as_array_mut().unwrap().push(setup(
            "windows-v0.24.0",
            SETUP_PUBLICO,
            Some(&huella_b()),
        ));
        let n = de_github(&json!([r.clone()]), "0.23.0", true).unwrap();
        assert!(
            n.url.ends_with("/PinDesk-Windows-x64-Setup.exe"),
            "{}",
            n.url
        );
        assert!(n.es_instalador());
        assert_eq!(n.tamano, Some(41_000_000));
        // El instalador sin huella no vale: el ZIP.
        let mut sin = publica("windows-v0.24.0");
        sin["assets"]
            .as_array_mut()
            .unwrap()
            .push(setup("windows-v0.24.0", SETUP_PUBLICO, None));
        let n = de_github(&json!([sin]), "0.23.0", true).unwrap();
        assert!(n.url.ends_with("/PinDesk-Windows-x64.zip"));
        assert!(!n.es_instalador());
        // Solo el instalador (sin ZIP) tambien vale.
        let solo = json!({"tag_name": "windows-v0.25.0", "draft": false, "prerelease": false, "body": "",
            "assets": [setup("windows-v0.25.0", SETUP_PUBLICO, Some(&huella_b()))]});
        assert_eq!(
            de_github(&json!([solo]), "0.23.0", true).unwrap().version,
            "0.25.0"
        );
        // En el de desarrollo, `PinDesk-Setup.exe` junto al ZIP de prueba.
        let mut p = buena("v0.24.0-prueba");
        p["assets"].as_array_mut().unwrap().push(setup(
            "v0.24.0-prueba",
            "PinDesk-Setup.exe",
            Some(&huella_b()),
        ));
        let n = de_github(&json!([p]), "0.23.0", false).unwrap();
        assert!(n.es_instalador());
        // Otro .exe cualquiera no es el instalador.
        let mut otro = publica("windows-v0.24.0");
        otro["assets"].as_array_mut().unwrap().push(setup(
            "windows-v0.24.0",
            "pindesk.exe",
            Some(&huella_b()),
        ));
        assert!(
            !de_github(&json!([otro]), "0.23.0", true)
                .unwrap()
                .es_instalador()
        );
        // La del servidor: por la direccion.
        let w = json!({"version": "0.24.0", "url": "https://x/PinDesk-Setup.EXE?x=1", "sha256": "b".repeat(64)});
        assert!(desde(&doc(w), "0.23.0").unwrap().es_instalador());
    }

    #[test]
    fn de_donde_mira_cada_edicion() {
        assert_eq!(
            url_de_releases(Edicion::Restringida),
            "https://api.github.com/repos/1xmanMAX/PINDESK-/releases?per_page=30"
        );
        assert_eq!(repo_de(Edicion::Completa), "1xmanMAX/PIXPIN_PRO_WINDOWS");
    }

    #[test]
    fn sin_parte_de_windows_no_hay_version() {
        let mut d = doc(json!(null));
        d.as_object_mut().unwrap().remove("windows");
        assert!(desde(&d, "0.0.1").is_none());
        assert!(desde(&json!({"sin": true}), "0.0.1").is_none());
    }

    #[test]
    fn sin_red_se_queda_la_version_nueva_ya_vista() {
        let nueva = |v: &str| Nueva {
            version: v.into(),
            url: format!("https://example.com/PinDesk-{v}.zip"),
            sha256: "0".repeat(64),
            tamano: None,
            notas: String::new(),
            obligatoria: false,
        };
        let vista = nueva("0.30.0");
        // Nadie contesto: la de antes sigue.
        assert_eq!(tras_mirar(Some(vista.clone()), None), Some(vista.clone()));
        assert_eq!(tras_mirar(None, None), None);
        // Contesto y no hay ninguna: se quita.
        assert_eq!(tras_mirar(Some(vista.clone()), Some(None)), None);
        // Contesto con otra: la nueva.
        let otra = nueva("0.31.0");
        assert_eq!(
            tras_mirar(Some(vista), Some(Some(otra.clone()))),
            Some(otra)
        );
    }
}
