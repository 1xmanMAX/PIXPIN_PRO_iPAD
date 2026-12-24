//! **«Por que se cerro PinDesk»** al abrir (`por_que_se_cerro.rs` de Windows,
//! 9-dic-2026; el dueno: «ponle un sistema para que directamente me de por
//! que se cerro»).
//!
//! Windows le pregunta a su registro de eventos; el Mac deja un informe
//! `.ips` en `~/Library/Logs/DiagnosticReports` por cada cierre de golpe.
//! Swift lee los recientes de PinDesk y los pasa a [`cierre_anterior`]; aqui
//! se elige el de la sesion anterior (por su PID y su hora, con el mismo
//! `casar` de Windows), se traduce la excepcion del Mac al codigo que
//! entiende `pindesk_sistema::por_que_se_cerro` y se diagnostica igual. Con
//! causa: el aviso (la explicacion, los datos tecnicos) y el informe anexado
//! a `fallo.txt`. **Sin causa** (forzar la salida, apagar el Mac, el
//! instalador) no sale nada, como en Windows y Android.

use std::sync::Mutex;

use fluent_bundle::FluentArgs;
use pindesk_sistema::informe_de_fallo::{self as f, SesionAnterior};
use pindesk_sistema::por_que_se_cerro::{self as pq, Causa, Diagnostico, FalloDeWindows, Tipo};

/// La sesion anterior que no se cerro bien, guardada al arrancar (antes de
/// abrir la nueva) y tomada una vez.
pub(crate) static ANTERIOR: Mutex<Option<SesionAnterior>> = Mutex::new(None);

/// Lo que ensena el aviso.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CierreAnterior {
    pub titulo: String,
    /// La causa, lo que estaba haciendo y los datos (para la ventana).
    pub texto: String,
    /// El informe tecnico (para «Copiar» y `fallo.txt`).
    pub tecnico: String,
    /// La carpeta de los registros (para «Abrir carpeta»).
    pub carpeta: String,
}

/// **Por que se cerro la vez anterior**, o `None` si salio bien o no hay
/// nada que lo explique. `informes`: el texto de los `.ips` recientes de
/// PinDesk, los que haya. Se puede llamar una sola vez por sesion.
#[uniffi::export]
pub fn cierre_anterior(informes: Vec<String>, exe: String, version: String, locale: String) -> Option<CierreAnterior> {
    let sesion = ANTERIOR.lock().ok()?.take()?;
    let carpeta = crate::informe_de_fallo::carpeta_de_registros()?;
    let ahora = f::ahora();
    let fallos: Vec<FalloDeWindows> = informes.iter().filter_map(|t| leer_ips(t)).collect();
    let evento = pq::casar(&fallos, &exe, &sesion, ahora);
    let mut d = pq::diagnosticar(&sesion, evento.as_ref(), &exe)?;
    if let Some(c) = d.modulo.as_deref().and_then(causa_del_mac) {
        if !matches!(d.causa, Causa::Panico | Causa::SinMemoria | Causa::PilaDesbordada | Causa::MemoriaDanada) {
            d.causa = c;
        }
    }
    if d.origen.contains("Windows") {
        d.origen = "informe del Mac (DiagnosticReports)";
    }
    let tecnico = pq::redactar(&d, &version, ahora);
    let _ = f::guardar(&carpeta, &tecnico);
    let t = catalogo(&locale);
    Some(CierreAnterior {
        titulo: t.t("cierre-titulo"),
        texto: mensaje(&t, &d, &version),
        tecnico,
        carpeta: carpeta.display().to_string(),
    })
}

fn catalogo(locale: &str) -> pindesk_store::Catalogo {
    pindesk_store::Catalogo::nuevo(pindesk_store::resolver_idioma(
        locale,
        pindesk_store::ajustes::PreferenciaIdioma::Sistema,
    ))
}

/// Los modulos del Mac que dicen mas que el codigo: la grafica (Metal, el
/// controlador de la GPU), el motor web (WebKit), el sonido (CoreAudio) y el
/// teclado (los metodos de entrada).
fn causa_del_mac(modulo: &str) -> Option<Causa> {
    let m = modulo.to_ascii_lowercase();
    let empieza = |p: &[&str]| p.iter().any(|x| m.starts_with(x));
    if empieza(&["metal", "agx", "amdradeon", "amdmtl", "intelmtl", "gpusw", "iogpu", "coreimage", "quartzcore"]) {
        Some(Causa::Grafica)
    } else if empieza(&["webkit", "javascriptcore", "webcore"]) {
        Some(Causa::MotorWeb)
    } else if empieza(&["coreaudio", "audiotoolbox", "avfaudio", "audiounit"]) {
        Some(Causa::Sonido)
    } else if empieza(&["hitoolbox", "textinput", "inputmethodkit"]) {
        Some(Causa::Teclado)
    } else {
        None
    }
}

/// La explicacion de la causa, con las que en el Mac no son las de Windows.
fn causa_en_el_mac(t: &pindesk_store::Catalogo, d: &Diagnostico) -> String {
    let modulo = d.modulo.clone().unwrap_or_default();
    match d.causa {
        Causa::Grafica => format!("Falló la parte gráfica del Mac ({modulo}). Actualizar macOS suele arreglarlo."),
        Causa::MotorWeb => format!("Falló el motor web del Mac (WebKit, {modulo})."),
        Causa::Sonido => format!("Falló el sonido del Mac ({modulo}). Puede ser un dispositivo que se desconectó."),
        Causa::Teclado => format!("Falló el teclado o el método de entrada del Mac ({modulo})."),
        Causa::NoRespondia => "macOS lo cerró porque no respondía.".to_string(),
        c => {
            let mut args = FluentArgs::new();
            args.set("modulo", modulo);
            t.t_args(c.clave(), &args)
        }
    }
}

/// El texto del aviso (el `mensaje` de Windows).
fn mensaje(t: &pindesk_store::Catalogo, d: &Diagnostico, version: &str) -> String {
    let mut s = format!("{}\n\n{}", t.t("cierre-intro"), causa_en_el_mac(t, d));
    if let Some(p) = &d.ultimo_paso {
        let mut a = FluentArgs::new();
        a.set("paso", p.clone());
        s.push_str(&format!("\n\n{}", t.t_args("cierre-haciendo", &a)));
    }
    s.push_str(&format!("\n\n{}", t.t("cierre-tecnico")));
    let mut dato = |clave: &str, valor: String| s.push_str(&format!("\n{}: {valor}", t.t(clave)));
    if let Some(m) = &d.modulo {
        let v = d.version_modulo.as_deref().unwrap_or_default();
        dato("cierre-dato-modulo", format!("{m} {v}").trim().to_string());
    }
    if let Some(c) = d.codigo {
        dato("cierre-dato-codigo", pq::codigo_en_hex(c));
    }
    if let Some(o) = &d.desplazamiento {
        dato("cierre-dato-desplazamiento", o.clone());
    }
    if let Some(m) = &d.motivo {
        dato("cierre-dato-motivo", m.clone());
    }
    dato("cierre-dato-version", d.version.clone().unwrap_or_else(|| version.to_string()));
    if let Some(c) = d.cuando_ms {
        dato("cierre-dato-cuando", f::sello(c));
    }
    s
}

/// **Un informe `.ips` del Mac**, como el fallo que apunta Windows: la
/// primera linea es la cabecera (JSON) y el resto el cuerpo (JSON). El
/// codigo de la excepcion del Mac pasa al de Windows que dice lo mismo.
pub fn leer_ips(texto: &str) -> Option<FalloDeWindows> {
    let (cabecera, cuerpo) = texto.split_once('\n')?;
    let cab: serde_json::Value = serde_json::from_str(cabecera.trim()).ok()?;
    let c: serde_json::Value = serde_json::from_str(cuerpo.trim()).ok()?;
    let txt = |v: &serde_json::Value| v.as_str().map(str::to_string);
    let app = txt(&c["procName"]).or_else(|| txt(&cab["app_name"]))?;
    let tipo = c["exception"]["type"].as_str().unwrap_or_default();
    let senal = c["exception"]["signal"].as_str().unwrap_or_default();
    let subtipo = c["exception"]["subtype"].as_str().unwrap_or_default().to_ascii_lowercase();
    let indicador = c["termination"]["indicator"].as_str().unwrap_or_default().to_ascii_lowercase();
    let codigo = if subtipo.contains("stack") || indicador.contains("stack overflow") {
        0xC000_00FD
    } else if tipo == "EXC_RESOURCE" || indicador.contains("memory") {
        0xC000_0017
    } else if tipo == "EXC_BAD_ACCESS" || senal == "SIGSEGV" || senal == "SIGBUS" {
        0xC000_0005
    } else if tipo == "EXC_BREAKPOINT" || tipo == "EXC_BAD_INSTRUCTION" || senal == "SIGTRAP" || senal == "SIGILL" {
        0x8000_0003
    } else if senal == "SIGABRT" || tipo == "EXC_CRASH" {
        0xC000_0409
    } else {
        return None;
    };
    // El modulo: la imagen del primer marco del hilo que fallo.
    let hilo = c["faultingThread"].as_u64().unwrap_or(0) as usize;
    let imagenes = c["usedImages"].as_array();
    let marcos = c["threads"].get(hilo).and_then(|h| h["frames"].as_array());
    let (modulo, desplazamiento) = marcos
        .and_then(|m| m.first())
        .map(|m| {
            let img = m["imageIndex"].as_u64().and_then(|i| imagenes?.get(i as usize));
            let nombre = img.and_then(|i| txt(&i["name"]));
            let off = m["imageOffset"].as_u64().map(|o| format!("0x{o:X}"));
            (nombre, off)
        })
        .unwrap_or((None, None));
    let cuando = txt(&c["captureTime"]).or_else(|| txt(&cab["timestamp"])).and_then(|t| hora_del_mac(&t));
    Some(FalloDeWindows {
        tipo: Tipo::Error,
        cuando_ms: cuando,
        app,
        version_app: txt(&cab["app_version"]),
        modulo,
        version_modulo: None,
        codigo: Some(codigo),
        desplazamiento,
        pid: c["pid"].as_u64().map(|p| p as u32),
        inicio_proceso_ms: None,
        ruta_modulo: None,
    })
}

/// `2026-12-23 10:20:30.12 +0100` → milisegundos desde 1970 (UTC).
pub fn hora_del_mac(t: &str) -> Option<u128> {
    let mut partes = t.split_whitespace();
    let fecha = partes.next()?;
    let hora = partes.next()?;
    let zona = partes.next().unwrap_or("+0000");
    let mut f = fecha.split('-').map(|n| n.parse::<i64>().ok());
    let (a, m, d) = (f.next()??, f.next()??, f.next()??);
    let mut h = hora.split(':');
    let hh: i64 = h.next()?.parse().ok()?;
    let mm: i64 = h.next()?.parse().ok()?;
    let ss: f64 = h.next()?.parse().ok()?;
    let signo = if zona.starts_with('-') { -1 } else { 1 };
    let z = zona.trim_start_matches(['+', '-']);
    let zh: i64 = z.get(..2)?.parse().ok()?;
    let zm: i64 = z.get(2..4).unwrap_or("00").parse().ok()?;
    // Dias desde 1970 (el algoritmo civil de Howard Hinnant).
    let y = if m <= 2 { a - 1 } else { a };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let dias = era * 146_097 + doe - 719_468;
    let segundos = dias * 86_400 + hh * 3600 + mm * 60 - signo * (zh * 3600 + zm * 60);
    let ms = segundos * 1000 + (ss * 1000.0) as i64;
    u128::try_from(ms).ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ips(pid: u32, tipo: &str, senal: &str, modulo: &str, cuando: &str) -> String {
        format!(
            "{{\"app_name\":\"PinDesk\",\"app_version\":\"0.25.31\",\"timestamp\":\"{cuando}\",\"bug_type\":\"309\"}}\n{}",
            serde_json::json!({
                "procName": "PinDesk", "pid": pid, "captureTime": cuando,
                "exception": {"type": tipo, "signal": senal},
                "faultingThread": 0,
                "threads": [{"frames": [{"imageIndex": 1, "imageOffset": 4096}]}],
                "usedImages": [{"name": "PinDesk"}, {"name": modulo}]
            })
        )
    }

    #[test]
    fn la_hora_del_informe_del_mac_pasa_a_utc() {
        assert_eq!(hora_del_mac("1970-01-01 01:00:00.00 +0100"), Some(0));
        assert_eq!(hora_del_mac("2026-12-23 10:20:30.50 +0000"), Some(1798021230500));
        assert_eq!(hora_del_mac("basura"), None);
    }

    #[test]
    fn un_informe_del_mac_dice_el_modulo_y_el_codigo_que_entiende_el_diagnostico() {
        let f = leer_ips(&ips(42, "EXC_BAD_ACCESS", "SIGSEGV", "AGXMetalG13X", "2026-12-23 10:20:30.00 +0000")).unwrap();
        assert_eq!(f.pid, Some(42));
        assert_eq!(f.codigo, Some(0xC000_0005));
        assert_eq!(f.modulo.as_deref(), Some("AGXMetalG13X"));
        assert_eq!(f.desplazamiento.as_deref(), Some("0x1000"));
        assert_eq!(causa_del_mac("AGXMetalG13X"), Some(Causa::Grafica));
        let a = leer_ips(&ips(1, "EXC_CRASH", "SIGABRT", "libsystem_kernel.dylib", "2026-12-23 10:20:30.00 +0000")).unwrap();
        assert_eq!(pq::clasificar(a.modulo.as_deref(), a.codigo, "PinDesk"), Causa::CierreDeSeguridad);
        // Caso negativo: lo que no es un informe no se toma por uno.
        assert_eq!(leer_ips("hola"), None);
        assert_eq!(leer_ips("{}\n{\"procName\":\"PinDesk\",\"exception\":{\"type\":\"EXC_GUARD\"}}"), None);
    }

    #[test]
    fn el_informe_de_la_sesion_anterior_es_el_de_su_pid_y_sin_el_no_se_avisa() {
        let cuando_ms = hora_del_mac("2026-12-23 10:20:30.00 +0000").unwrap();
        let sesion = SesionAnterior {
            pid: Some(42),
            inicio_ms: Some(cuando_ms - 60_000),
            version: Some("0.25.31".into()),
            ultimo_paso: "2026-12-23 10:20:00 UTC Abrir un lienzo".into(),
            informe: None,
            volcado: None,
        };
        let fallos = vec![
            leer_ips(&ips(7, "EXC_BAD_ACCESS", "SIGSEGV", "WebCore", "2026-12-23 10:20:30.00 +0000")).unwrap(),
            leer_ips(&ips(42, "EXC_BAD_ACCESS", "SIGSEGV", "AGXMetalG13X", "2026-12-23 10:20:30.00 +0000")).unwrap(),
        ];
        let e = pq::casar(&fallos, "PinDesk", &sesion, cuando_ms + 120_000).unwrap();
        assert_eq!(e.modulo.as_deref(), Some("AGXMetalG13X"));
        let d = pq::diagnosticar(&sesion, Some(&e), "PinDesk").unwrap();
        assert_eq!(d.ultimo_paso.as_deref(), Some("Abrir un lienzo"));
        let t = catalogo("es-ES");
        let texto = mensaje(&t, &Diagnostico { causa: Causa::Grafica, ..d.clone() }, "0.25.31");
        assert!(texto.contains("parte gráfica del Mac"), "{texto}");
        assert!(texto.contains("Abrir un lienzo"), "{texto}");
        // Caso negativo: sin informe de esa sesion (forzar la salida), nada.
        assert!(pq::casar(&fallos[..1], "PinDesk", &sesion, cuando_ms + 120_000).is_none());
        assert!(pq::diagnosticar(&SesionAnterior { ultimo_paso: String::new(), ..sesion }, None, "PinDesk").is_none());
    }
}
