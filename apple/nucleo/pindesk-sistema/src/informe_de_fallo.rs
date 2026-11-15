//! **El informe de fallos** (13-nov-2026, puerto de `data/CrashLog.kt` de
//! Android 0.215–0.216, `da3d2bda` y `0beab7ea`).
//!
//! El ejecutable va con `panic = "abort"` y sin consola: un panico dejaba
//! una linea en el registro (si el registro ya estaba abierto) y nada mas.
//! El usuario no sabia que habia pasado ni tenia nada que mandar. Ahora:
//!
//! - **El gancho del panico** ([`al_panicar`]) escribe un informe con el
//!   mensaje, el sitio (fichero y linea), el hilo, la traza, la seccion de
//!   Ajustes que estaba abierta ([`poner_seccion`]) y los ultimos pasos
//!   ([`paso`]).
//! - **No pisa el anterior**: el nuevo va delante y el de antes detras de
//!   «— Antes —», con un tope de [`TOPE`] letras (lo que cabe al pegarlo).
//! - **Los cierres sin traza** (un reventon nativo, Windows matando el
//!   proceso): al arrancar se deja la marca de sesion abierta
//!   ([`abrir_sesion`]) y al salir bien se quita ([`cerrar_sesion`]). Si al
//!   arrancar sigue ahi y no hay informe de panico, se escribe uno con el
//!   rastro paso a paso que quedo en disco ([`recoger_cierre_sin_traza`]).
//! - **A la vista al abrir** ([`pendiente`]): la app lo ensena con «Copiar»
//!   y «Descartar»; descartar solo quita la marca de pendiente
//!   ([`descartar`]), el fichero se queda.
//!
//! Portable y sin dependencias: lo prueba la CI en Linux.

use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// El fichero del informe (acumulado).
pub const FICHERO: &str = "fallo.txt";
/// Hay un informe sin ver.
const PENDIENTE: &str = "fallo-pendiente";
/// La sesion sigue abierta (no se salio bien).
const SESION: &str = "sesion-abierta";
/// El rastro paso a paso, para los cierres sin traza.
const RASTRO: &str = "rastro.txt";
/// Lo que se guarda como mucho, en letras.
pub const TOPE: usize = 60_000;
/// Cuantos pasos se recuerdan.
pub const PASOS: usize = 40;
/// Lo que separa el informe nuevo del de antes.
pub const ANTES: &str = "— Antes —";

struct Estado {
    carpeta: Option<PathBuf>,
    pasos: VecDeque<String>,
    seccion: Option<String>,
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado {
    carpeta: None,
    pasos: VecDeque::new(),
    seccion: None,
});

fn estado() -> std::sync::MutexGuard<'static, Estado> {
    // Un panico con el candado cogido no puede dejar el informe sin hacer.
    ESTADO.lock().unwrap_or_else(|e| e.into_inner())
}

fn ahora_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

/// `AAAA-MM-DD hh:mm:ss` en UTC, sin crates de fechas.
pub fn sello(ms: u128) -> String {
    let s = (ms / 1000) as i64;
    let (dias, resto) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // Dias desde 1970 a fecha civil (Howard Hinnant).
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{a:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC",
        resto / 3600,
        resto % 3600 / 60,
        resto % 60
    )
}

/// Donde se guarda todo (la carpeta de los registros). Sin ella, el rastro
/// solo vive en memoria.
pub fn instalar(carpeta: &Path) {
    let _ = fs::create_dir_all(carpeta);
    estado().carpeta = Some(carpeta.to_path_buf());
}

/// **Un paso del rastro**: «abre Ajustes», «Ajustes › Voz»... Lo justo para
/// saber que se estaba haciendo cuando no hay traza. Se queda en memoria y,
/// con la carpeta puesta, en disco (pocas lineas: se reescribe entero).
pub fn paso(texto: impl Into<String>) {
    let linea = format!("{} {}", sello(ahora_ms()), texto.into());
    let (carpeta, todo) = {
        let mut e = estado();
        if e.pasos.len() >= PASOS {
            e.pasos.pop_front();
        }
        e.pasos.push_back(linea);
        let todo: Vec<String> = e.pasos.iter().cloned().collect();
        (e.carpeta.clone(), todo)
    };
    if let Some(c) = carpeta {
        let _ = fs::write(c.join(RASTRO), todo.join("\n"));
    }
}

/// Los pasos recordados, del mas viejo al mas nuevo.
pub fn pasos() -> Vec<String> {
    estado().pasos.iter().cloned().collect()
}

/// **La seccion de Ajustes que esta abierta** (o `None` al cerrarlos): va en
/// el informe como «Dentro». Cambiar de seccion es tambien un paso.
pub fn poner_seccion(seccion: Option<&str>) {
    let cambia = {
        let mut e = estado();
        let nueva = seccion.map(str::to_string);
        let cambia = e.seccion != nueva;
        e.seccion = nueva;
        cambia
    };
    if cambia {
        paso(match seccion {
            Some(s) => format!("Ajustes › {s}"),
            None => "Ajustes cerrados".to_string(),
        });
    }
}

/// La seccion apuntada.
pub fn seccion() -> Option<String> {
    estado().seccion.clone()
}

/// Lo que lleva un informe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Datos {
    pub version: String,
    pub cuando_ms: u128,
    pub mensaje: String,
    /// `fichero:linea:columna` del panico.
    pub donde: Option<String>,
    pub hilo: String,
    pub seccion: Option<String>,
    pub pasos: Vec<String>,
    pub traza: String,
}

/// **El texto del informe**: cabecera, donde, el rastro y la traza.
pub fn redactar(d: &Datos) -> String {
    let mut s = String::new();
    s.push_str(&format!("PinDesk crash — {}\n", sello(d.cuando_ms)));
    s.push_str(&format!(
        "PinDesk {} · {} {}\n",
        d.version,
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    s.push_str(&format!("Hilo: {}\n", d.hilo));
    if let Some(w) = &d.donde {
        s.push_str(&format!("Donde: {w}\n"));
    }
    if let Some(sec) = &d.seccion {
        s.push_str(&format!("Dentro: Ajustes › {sec}\n"));
    }
    s.push_str(&format!("Motivo: {}\n", d.mensaje.trim()));
    if !d.pasos.is_empty() {
        s.push_str("\nUltimos pasos:\n");
        for p in &d.pasos {
            s.push_str(&format!("  {p}\n"));
        }
    }
    let traza = d.traza.trim();
    if !traza.is_empty() {
        s.push_str("\nTraza:\n");
        s.push_str(traza);
        s.push('\n');
    }
    s
}

/// El informe nuevo delante del de antes, sin pasarse de [`TOPE`] (lo que
/// sobra es lo mas viejo, que es lo que menos falta hace).
pub fn juntar(nuevo: &str, antes: Option<&str>) -> String {
    let todo = match antes.map(str::trim).filter(|a| !a.is_empty()) {
        Some(a) => format!("{nuevo}\n\n{ANTES}\n{a}"),
        None => nuevo.to_string(),
    };
    if todo.chars().count() <= TOPE {
        return todo;
    }
    todo.chars().take(TOPE).collect()
}

/// **Guarda un informe** en `carpeta` sin pisar el anterior y lo deja
/// pendiente de ver. Devuelve la ruta del fichero.
pub fn guardar(carpeta: &Path, informe: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(carpeta)?;
    let ruta = carpeta.join(FICHERO);
    let antes = fs::read_to_string(&ruta).ok();
    fs::write(&ruta, juntar(informe, antes.as_deref()))?;
    fs::write(carpeta.join(PENDIENTE), b"1")?;
    Ok(ruta)
}

/// El informe por ver, si hay: el texto entero.
pub fn pendiente(carpeta: &Path) -> Option<String> {
    if !carpeta.join(PENDIENTE).is_file() {
        return None;
    }
    fs::read_to_string(carpeta.join(FICHERO))
        .ok()
        .filter(|t| !t.trim().is_empty())
}

/// Lo nuevo de un informe acumulado: hasta «— Antes —».
pub fn lo_ultimo(informe: &str) -> &str {
    match informe.find(&format!("\n{ANTES}")) {
        Some(i) => informe[..i].trim_end(),
        None => informe.trim_end(),
    }
}

/// Ya se vio: deja de estar pendiente (el fichero se queda).
pub fn descartar(carpeta: &Path) {
    let _ = fs::remove_file(carpeta.join(PENDIENTE));
}

/// **Al arrancar**: apunta que la sesion esta abierta.
pub fn abrir_sesion(carpeta: &Path) {
    let _ = fs::create_dir_all(carpeta);
    let _ = fs::write(carpeta.join(SESION), b"1");
}

/// **Al salir bien**: quita la marca.
pub fn cerrar_sesion(carpeta: &Path) {
    let _ = fs::remove_file(carpeta.join(SESION));
}

/// **Un cierre sin traza**: si la sesion anterior no se cerro bien y no dejo
/// informe pendiente, escribe uno con el rastro que quedo en disco. Hay que
/// llamarlo ANTES de [`abrir_sesion`]. Devuelve si escribio algo.
pub fn recoger_cierre_sin_traza(carpeta: &Path, version: &str) -> bool {
    if !carpeta.join(SESION).is_file() || carpeta.join(PENDIENTE).is_file() {
        return false;
    }
    let rastro = fs::read_to_string(carpeta.join(RASTRO)).unwrap_or_default();
    let d = Datos {
        version: version.to_string(),
        cuando_ms: ahora_ms(),
        mensaje: "PinDesk se cerro sin dejar traza (la sesion anterior no termino bien)"
            .to_string(),
        donde: None,
        hilo: "-".to_string(),
        seccion: None,
        pasos: rastro
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_string)
            .collect(),
        traza: String::new(),
    };
    guardar(carpeta, &redactar(&d)).is_ok()
}

/// **El gancho del panico**: redacta el informe con la traza y lo guarda en
/// la carpeta de [`instalar`]. Devuelve el texto (para el registro).
pub fn al_panicar(info: &std::panic::PanicHookInfo<'_>, version: &str) -> String {
    let mensaje = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panico sin mensaje".to_string());
    let donde = info
        .location()
        .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
    let hilo = std::thread::current().name().map_or_else(
        || format!("{:?}", std::thread::current().id()),
        str::to_string,
    );
    let d = Datos {
        version: version.to_string(),
        cuando_ms: ahora_ms(),
        mensaje,
        donde,
        hilo,
        seccion: seccion(),
        pasos: pasos(),
        traza: std::backtrace::Backtrace::force_capture().to_string(),
    };
    let texto = redactar(&d);
    let carpeta = estado().carpeta.clone();
    if let Some(c) = carpeta {
        let _ = guardar(&c, &texto);
    }
    texto
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(nombre: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!(
            "pindesk-fallo-{nombre}-{}-{}",
            std::process::id(),
            ahora_ms()
        ));
        let _ = fs::remove_dir_all(&c);
        c
    }

    #[test]
    fn el_sello_es_la_fecha_de_verdad() {
        assert_eq!(sello(0), "1970-01-01 00:00:00 UTC");
        // 13-nov-2026 10:20:30 UTC.
        assert_eq!(sello(1_794_565_230_000), "2026-11-13 10:20:30 UTC");
        assert_eq!(sello(951_782_400_000), "2000-02-29 00:00:00 UTC");
    }

    #[test]
    fn el_informe_dice_donde_que_seccion_los_pasos_y_la_traza() {
        let t = redactar(&Datos {
            version: "0.20.0".into(),
            cuando_ms: 0,
            mensaje: "indice fuera de rango".into(),
            donde: Some("apps/pindesk/src/ventana_ajustes.rs:120:9".into()),
            hilo: "ajustes".into(),
            seccion: Some("Voz".into()),
            pasos: vec!["abre Ajustes".into(), "Ajustes › Voz".into()],
            traza: "0: pindesk::ventana_ajustes::pintar\n  at ventana_ajustes.rs:120".into(),
        });
        assert!(t.contains("PinDesk 0.20.0"));
        assert!(t.contains("Donde: apps/pindesk/src/ventana_ajustes.rs:120:9"));
        assert!(t.contains("Dentro: Ajustes › Voz"));
        assert!(t.contains("  Ajustes › Voz\n"));
        assert!(t.contains("Traza:\n0: pindesk::ventana_ajustes::pintar"));
        assert!(t.contains("Motivo: indice fuera de rango"));
    }

    #[test]
    fn caso_negativo_sin_seccion_ni_traza_no_salen_sus_lineas() {
        let t = redactar(&Datos {
            mensaje: "x".into(),
            ..Datos::default()
        });
        assert!(!t.contains("Dentro:"));
        assert!(!t.contains("Traza:"));
        assert!(!t.contains("Ultimos pasos"));
    }

    #[test]
    fn un_informe_nuevo_no_pisa_el_anterior_y_queda_pendiente() {
        let c = carpeta("pisar");
        assert!(pendiente(&c).is_none());
        guardar(&c, "primero").unwrap();
        descartar(&c);
        assert!(pendiente(&c).is_none(), "descartado no se ensena");
        guardar(&c, "segundo").unwrap();
        let t = pendiente(&c).expect("pendiente");
        assert!(t.starts_with("segundo"));
        assert!(t.contains(ANTES) && t.contains("primero"));
        assert_eq!(lo_ultimo(&t), "segundo");
        descartar(&c);
        // El fichero se queda: descartar no borra la historia.
        assert!(c.join(FICHERO).is_file());
        let _ = fs::remove_dir_all(&c);
    }

    #[test]
    fn el_acumulado_no_pasa_del_tope() {
        let viejo = "a".repeat(TOPE);
        let t = juntar("nuevo", Some(&viejo));
        assert_eq!(t.chars().count(), TOPE);
        assert!(t.starts_with("nuevo"));
    }

    #[test]
    fn un_cierre_sin_traza_deja_informe_con_el_rastro() {
        let c = carpeta("sin-traza");
        // Salir bien: nada que recoger.
        abrir_sesion(&c);
        cerrar_sesion(&c);
        assert!(!recoger_cierre_sin_traza(&c, "0.20.0"));
        // Morir sin traza: la marca sigue y el rastro esta en disco.
        abrir_sesion(&c);
        fs::write(c.join(RASTRO), "x abre Ajustes\ny Ajustes › Voz").unwrap();
        assert!(recoger_cierre_sin_traza(&c, "0.20.0"));
        let t = pendiente(&c).expect("pendiente");
        assert!(t.contains("sin dejar traza"));
        assert!(t.contains("y Ajustes › Voz"));
        // Caso negativo: con un informe de panico pendiente no se duplica.
        assert!(!recoger_cierre_sin_traza(&c, "0.20.0"));
        let _ = fs::remove_dir_all(&c);
    }

    #[test]
    fn el_rastro_recuerda_los_ultimos_pasos_y_la_seccion() {
        for i in 0..(PASOS + 5) {
            paso(format!("paso {i}"));
        }
        let p = pasos();
        assert_eq!(p.len(), PASOS);
        assert!(p.last().unwrap().ends_with(&format!("paso {}", PASOS + 4)));
        poner_seccion(Some("Voz"));
        assert_eq!(seccion().as_deref(), Some("Voz"));
        assert!(pasos().last().unwrap().ends_with("Ajustes › Voz"));
        poner_seccion(None);
        assert_eq!(seccion(), None);
    }
}
