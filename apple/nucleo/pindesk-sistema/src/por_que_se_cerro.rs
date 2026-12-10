//! **Por que se cerro PinDesk** (9-dic-2026). El dueno: «ponle un sistema
//! para que directamente me de por que se cerro».
//!
//! PinDesk en Windows se cerraba a veces de golpe sin dejar ni una linea de
//! panico: un `__fastfail` (el aborto de Rust, `0xC0000409`), un monton
//! danado (`0xC0000374`) o un fallo dentro de otro DLL (el controlador de la
//! grafica, WebView2) se saltan el filtro de excepciones del vigia. Windows,
//! en cambio, si los apunta en su registro de eventos (Aplicacion): el 1000
//! «Application Error» con el modulo culpable, el 1001 de WER y el 1002
//! «Application Hang».
//!
//! Al abrir despues de una sesion que no se cerro bien
//! ([`crate::informe_de_fallo::sesion_anterior`]) se busca la causa, por
//! orden:
//!
//! 1. Lo que escribio la propia sesion: un panico o un fallo nativo en
//!    `fallo.txt`, o un cuelgue en el rastro.
//! 2. Los eventos de Windows de `pindesk.exe` con el PID de esa sesion (o,
//!    sin PID, dentro de su hora): [`leer_eventos`], [`interpretar`],
//!    [`casar`].
//! 3. Nada de eso: apagar Windows, el Administrador de tareas o el
//!    instalador. **No se dice nada** (la decision de Android del
//!    29-nov-2026: sin falsos avisos).
//!
//! [`clasificar`] traduce el modulo y el codigo a una causa sencilla
//! ([`Causa::clave`] es su texto en el catalogo). Todo es puro: lo prueba la
//! CI en Linux; la consulta a Windows esta en `pindesk_shell::eventos`.

use crate::informe_de_fallo::{SesionAnterior, dias_desde_1970, sello};

/// **La causa, dicha para cualquiera.** Cada una tiene su texto en el
/// catalogo ([`Causa::clave`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Causa {
    /// El controlador de la tarjeta grafica (AMD, NVIDIA, Intel, Direct3D).
    Grafica,
    /// El motor web (WebView2 / Edge).
    MotorWeb,
    /// El sonido de Windows.
    Sonido,
    /// El teclado o el metodo de entrada de Windows.
    Teclado,
    /// Una extension del Explorador (abrir y guardar ficheros).
    Explorador,
    /// Memoria danada (`0xC0000374`).
    MemoriaDanada,
    /// Cierre de seguridad o aborto interno (`0xC0000409`...).
    CierreDeSeguridad,
    /// Acceso a memoria no valida (`0xC0000005`).
    AccesoAMemoria,
    /// Pila desbordada (`0xC00000FD`).
    PilaDesbordada,
    /// Sin memoria.
    SinMemoria,
    /// Una excepcion de C++ que nadie atendio (en una biblioteca).
    ExcepcionCpp,
    /// Windows lo cerro porque no respondia (1002 o 1001 de cuelgue).
    NoRespondia,
    /// Se quedo colgado y no volvio (el rastro acaba en «no responde»): lo
    /// cerro Windows o quien lo usaba.
    Colgado,
    /// El vigia lo cerro: colgado con la captura encima de todo.
    CapturaColgada,
    /// Un error interno de PinDesk (un panico, con su sitio).
    Panico,
    /// Un fallo dentro del propio PinDesk (en `pindesk.exe`).
    DentroDePinDesk,
    /// Otro modulo; va con su nombre.
    Otra,
}

impl Causa {
    /// La clave de su explicacion en el catalogo Fluent (lleva `$modulo`).
    pub fn clave(self) -> &'static str {
        match self {
            Causa::Grafica => "cierre-causa-grafica",
            Causa::MotorWeb => "cierre-causa-motor-web",
            Causa::Sonido => "cierre-causa-sonido",
            Causa::Teclado => "cierre-causa-teclado",
            Causa::Explorador => "cierre-causa-explorador",
            Causa::MemoriaDanada => "cierre-causa-memoria-danada",
            Causa::CierreDeSeguridad => "cierre-causa-seguridad",
            Causa::AccesoAMemoria => "cierre-causa-acceso-memoria",
            Causa::PilaDesbordada => "cierre-causa-pila",
            Causa::SinMemoria => "cierre-causa-sin-memoria",
            Causa::ExcepcionCpp => "cierre-causa-excepcion",
            Causa::NoRespondia => "cierre-causa-no-respondia",
            Causa::Colgado => "cierre-causa-colgado",
            Causa::CapturaColgada => "cierre-causa-captura-colgada",
            Causa::Panico => "cierre-causa-panico",
            Causa::DentroDePinDesk => "cierre-causa-pindesk",
            Causa::Otra => "cierre-causa-otra",
        }
    }

    /// Todas, para comprobar que cada una tiene su texto.
    pub const TODAS: [Causa; 17] = [
        Causa::Grafica,
        Causa::MotorWeb,
        Causa::Sonido,
        Causa::Teclado,
        Causa::Explorador,
        Causa::MemoriaDanada,
        Causa::CierreDeSeguridad,
        Causa::AccesoAMemoria,
        Causa::PilaDesbordada,
        Causa::SinMemoria,
        Causa::ExcepcionCpp,
        Causa::NoRespondia,
        Causa::Colgado,
        Causa::CapturaColgada,
        Causa::Panico,
        Causa::DentroDePinDesk,
        Causa::Otra,
    ];

    /// En espanol, para `fallo.txt` y el registro.
    pub fn en_breve(self) -> &'static str {
        match self {
            Causa::Grafica => "el controlador de la tarjeta grafica",
            Causa::MotorWeb => "el motor web (WebView2)",
            Causa::Sonido => "el sonido de Windows",
            Causa::Teclado => "el teclado o el metodo de entrada de Windows",
            Causa::Explorador => "una extension del Explorador",
            Causa::MemoriaDanada => "memoria danada",
            Causa::CierreDeSeguridad => "cierre de seguridad / aborto interno",
            Causa::AccesoAMemoria => "acceso a memoria no valida",
            Causa::PilaDesbordada => "pila desbordada",
            Causa::SinMemoria => "sin memoria",
            Causa::ExcepcionCpp => "excepcion de C++ sin atender",
            Causa::NoRespondia => "Windows lo cerro porque no respondia",
            Causa::Colgado => "se quedo colgado y no volvio a responder",
            Causa::CapturaColgada => "colgado con la captura encima: el vigia lo cerro",
            Causa::Panico => "error interno de PinDesk (panico)",
            Causa::DentroDePinDesk => "fallo dentro de PinDesk",
            Causa::Otra => "fallo en otro modulo",
        }
    }
}

const NO_RESPONDE: &str = "no responde (";
const SE_RINDE: &str = "PinDesk sale";

/// **La causa sencilla** de un modulo (`amdxx64.dll`...) y un codigo de
/// excepcion. `exe`: el nombre del ejecutable (`pindesk.exe`).
pub fn clasificar(modulo: Option<&str>, codigo: Option<u32>, exe: &str) -> Causa {
    let m = modulo.map(str::to_ascii_lowercase).unwrap_or_default();
    let m = m.as_str();
    // Lo que dice mas que el modulo (el monton danado siempre sale en
    // ntdll; una pila desbordada, donde caiga).
    match codigo {
        Some(0xC000_0374) => return Causa::MemoriaDanada,
        Some(0xC000_00FD) => return Causa::PilaDesbordada,
        Some(0xC000_0017) | Some(0xC000_012D) => return Causa::SinMemoria,
        _ => {}
    }
    let empieza = |prefijos: &[&str]| prefijos.iter().any(|p| m.starts_with(p));
    if empieza(&[
        "amdxx64",
        "amdxc64",
        "amdxn64",
        "amdxx32",
        "atiumd",
        "aticfx",
        "atidxx",
        "atig6",
        "atio6",
        "amdvlk",
        "amdihk",
        "nvwgf2um",
        "nvd3dum",
        "nvoglv",
        "nvldumd",
        "nvgpucomp",
        "nvumdshim",
        "igd",
        "igc",
        "igxel",
        "ig9icd",
        "ig75icd",
        "ig7icd",
        "d3d9",
        "d3d10",
        "d3d11",
        "d3d12",
        "dxgi",
        "dxcore",
        "dcomp",
        "opengl32",
        "vulkan-1",
    ]) {
        return Causa::Grafica;
    }
    if empieza(&[
        "embeddedbrowserwebview",
        "msedge",
        "webview2loader",
        "microsoft.web.webview2",
    ]) {
        return Causa::MotorWeb;
    }
    if empieza(&[
        "audioses", "mmdevapi", "audioeng", "xaudio2", "wdmaud", "avrt",
    ]) {
        return Causa::Sonido;
    }
    if empieza(&["textinputframework", "msctf", "inputhost", "imjp", "chsime"]) {
        return Causa::Teclado;
    }
    if empieza(&[
        "windows.storage",
        "explorerframe",
        "thumbcache",
        "shell32",
        "comdlg32",
    ]) {
        return Causa::Explorador;
    }
    match codigo {
        Some(0xC000_0409) | Some(0x8000_0003) | Some(0xC000_001D) | Some(0x4000_0015) => {
            Causa::CierreDeSeguridad
        }
        Some(0xE06D_7363) => Causa::ExcepcionCpp,
        Some(0xC000_0005) | Some(0xC000_0006) => Causa::AccesoAMemoria,
        _ if !m.is_empty() && m == exe.to_ascii_lowercase() => Causa::DentroDePinDesk,
        // Sin modulo: lo apunto el propio filtro de PinDesk.
        _ if m.is_empty() => Causa::DentroDePinDesk,
        _ => Causa::Otra,
    }
}

// --- Los eventos de Windows -------------------------------------------------

/// Un `<Event>` del registro de Windows, sin interpretar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Evento {
    pub id: u32,
    pub proveedor: String,
    pub cuando_ms: Option<u128>,
    /// Los `<Data>` de `EventData`, en orden: su `Name` (si lo lleva) y su
    /// valor.
    pub datos: Vec<(Option<String>, String)>,
}

impl Evento {
    /// El dato `nombre`, o si no lleva nombres, el de la posicion `i`.
    fn dato(&self, nombre: &str, i: usize) -> Option<&str> {
        let con_nombre = self.datos.iter().any(|(n, _)| n.is_some());
        let v = if con_nombre {
            self.datos
                .iter()
                .find(|(n, _)| n.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(nombre)))
                .map(|(_, v)| v.as_str())
                .or_else(|| self.datos.get(i).map(|(_, v)| v.as_str()))
        } else {
            self.datos.get(i).map(|(_, v)| v.as_str())
        };
        v.map(str::trim).filter(|v| !v.is_empty())
    }
}

/// **La salida de `wevtutil`** a texto: UTF-16 (con o sin BOM) o UTF-8.
pub fn texto_de_salida(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let utf16 = bytes.starts_with(&[0xFF, 0xFE])
        || (bytes.len() >= 4 && bytes.len() % 2 == 0 && bytes[1] == 0 && bytes[3] == 0);
    if utf16 {
        let b = bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes);
        let u: Vec<u16> = b
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn desescapar(t: &str) -> String {
    t.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// El valor del atributo `nombre` dentro de una etiqueta (`Name='x'`).
fn atributo(etiqueta: &str, nombre: &str) -> Option<String> {
    let mut desde = 0;
    while let Some(i) = etiqueta[desde..].find(nombre) {
        let i = desde + i;
        desde = i + nombre.len();
        let antes_ok = i == 0 || etiqueta.as_bytes()[i - 1].is_ascii_whitespace();
        let resto = etiqueta[desde..].trim_start();
        let Some(resto) = resto.strip_prefix('=') else {
            continue;
        };
        if !antes_ok {
            continue;
        }
        let resto = resto.trim_start();
        let comilla = resto.chars().next()?;
        if comilla != '\'' && comilla != '"' {
            return None;
        }
        let fin = resto[1..].find(comilla)?;
        return Some(desescapar(&resto[1..1 + fin]));
    }
    None
}

/// Las aperturas de `<nombre` (seguidas de espacio, `>` o `/`): la etiqueta
/// entera (sin `<` ni `>`) y donde acaba.
fn etiquetas<'a>(xml: &'a str, nombre: &'a str) -> impl Iterator<Item = (&'a str, usize)> + 'a {
    let buscado = format!("<{nombre}");
    let mut desde = 0;
    std::iter::from_fn(move || {
        loop {
            let i = desde + xml[desde..].find(&buscado)?;
            let tras = i + buscado.len();
            desde = tras;
            match xml.as_bytes().get(tras) {
                Some(b' ' | b'>' | b'/' | b'\t' | b'\r' | b'\n') => {}
                _ => continue,
            }
            let fin = tras + xml[tras..].find('>')?;
            desde = fin + 1;
            return Some((&xml[i + 1..fin], fin + 1));
        }
    })
}

/// El texto de `<nombre ...>texto</nombre>`.
fn texto_de(xml: &str, nombre: &str) -> Option<String> {
    let (etiqueta, fin) = etiquetas(xml, nombre).next()?;
    if etiqueta.ends_with('/') {
        return Some(String::new());
    }
    let cierre = xml[fin..].find(&format!("</{nombre}>"))?;
    Some(desescapar(&xml[fin..fin + cierre]))
}

/// **Los eventos de un XML de `wevtutil qe ... /f:xml`** (uno tras otro, sin
/// raiz) o de `EvtRender`. Lo que no se entiende se salta.
pub fn leer_eventos(xml: &str) -> Vec<Evento> {
    let mut v = Vec::new();
    let mut desde = 0;
    while let Some((_, ini)) = etiquetas(&xml[desde..], "Event").next() {
        let ini = desde + ini;
        let Some(fin) = xml[ini..].find("</Event>").map(|f| ini + f) else {
            break;
        };
        let cuerpo = &xml[ini..fin];
        desde = fin + "</Event>".len();
        let Some(id) = texto_de(cuerpo, "EventID").and_then(|t| t.trim().parse().ok()) else {
            continue;
        };
        let proveedor = etiquetas(cuerpo, "Provider")
            .next()
            .and_then(|(e, _)| atributo(e, "Name"))
            .unwrap_or_default();
        let cuando_ms = etiquetas(cuerpo, "TimeCreated")
            .next()
            .and_then(|(e, _)| atributo(e, "SystemTime"))
            .and_then(|t| leer_hora_iso(&t));
        let mut datos = Vec::new();
        if let Some(ed) = cuerpo.find("<EventData") {
            let ed = &cuerpo[ed..];
            for (etiqueta, fin_e) in etiquetas(ed, "Data") {
                let nombre = atributo(etiqueta, "Name");
                let valor = if etiqueta.ends_with('/') {
                    String::new()
                } else {
                    ed[fin_e..]
                        .find("</Data>")
                        .map(|c| desescapar(&ed[fin_e..fin_e + c]))
                        .unwrap_or_default()
                };
                datos.push((nombre, valor));
            }
        }
        v.push(Evento {
            id,
            proveedor,
            cuando_ms,
            datos,
        });
    }
    v
}

/// `2026-12-08T10:20:31.5123456Z` a ms desde 1970.
pub fn leer_hora_iso(t: &str) -> Option<u128> {
    let t = t.trim().trim_end_matches('Z');
    let (fecha, hora) = t.split_once('T')?;
    let f: Vec<i64> = fecha
        .split('-')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let (hms, frac) = hora.split_once('.').unwrap_or((hora, ""));
    let h: Vec<i64> = hms
        .split(':')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    if f.len() != 3 || h.len() != 3 {
        return None;
    }
    let ms_frac: i64 = format!("{frac:0<3}")[..3].parse().unwrap_or(0);
    let s = dias_desde_1970(f[0], f[1], f[2]) * 86_400 + h[0] * 3600 + h[1] * 60 + h[2];
    u128::try_from(s * 1000 + ms_frac).ok()
}

/// Un numero en hexadecimal, con o sin `0x`.
fn hex(t: &str) -> Option<u64> {
    let t = t.trim();
    let t = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    u64::from_str_radix(t, 16).ok()
}

/// Un FILETIME (100 ns desde 1601) a ms desde 1970.
pub fn filetime_a_ms(ft: u64) -> Option<u128> {
    u128::from(ft / 10_000).checked_sub(11_644_473_600_000)
}

/// De que evento sale un [`FalloDeWindows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    /// 1000 «Application Error».
    Error,
    /// 1001 «Windows Error Reporting» (sin PID).
    Wer,
    /// 1002 «Application Hang».
    Cuelgue,
}

/// **Lo que dice Windows** de un cierre.
#[derive(Debug, Clone, PartialEq)]
pub struct FalloDeWindows {
    pub tipo: Tipo,
    pub cuando_ms: Option<u128>,
    pub app: String,
    pub version_app: Option<String>,
    pub modulo: Option<String>,
    pub version_modulo: Option<String>,
    pub codigo: Option<u32>,
    pub desplazamiento: Option<String>,
    pub pid: Option<u32>,
    pub inicio_proceso_ms: Option<u128>,
    pub ruta_modulo: Option<String>,
}

/// **Un evento 1000, 1001 o 1002** a lo que dice. `None` con otro evento.
pub fn interpretar(e: &Evento) -> Option<FalloDeWindows> {
    let p = e.proveedor.to_ascii_lowercase();
    let mut f = FalloDeWindows {
        tipo: Tipo::Error,
        cuando_ms: e.cuando_ms,
        app: String::new(),
        version_app: None,
        modulo: None,
        version_modulo: None,
        codigo: None,
        desplazamiento: None,
        pid: None,
        inicio_proceso_ms: None,
        ruta_modulo: None,
    };
    let texto = |v: Option<&str>| v.map(str::to_string);
    match (e.id, p.as_str()) {
        (1000, "application error") => {
            // AppName, AppVersion, AppTimeStamp, ModuleName, ModuleVersion,
            // ModuleTimeStamp, ExceptionCode, FaultOffset, ProcessId,
            // ProcessCreationTime, AppPath, ModulePath.
            f.app = e.dato("AppName", 0)?.to_string();
            f.version_app = texto(e.dato("AppVersion", 1));
            f.modulo = texto(e.dato("ModuleName", 3));
            f.version_modulo = texto(e.dato("ModuleVersion", 4));
            f.codigo = e.dato("ExceptionCode", 6).and_then(hex).map(|c| c as u32);
            f.desplazamiento = e
                .dato("FaultOffset", 7)
                .and_then(hex)
                .map(|o| format!("0x{o:X}"));
            f.pid = e.dato("ProcessId", 8).and_then(hex).map(|p| p as u32);
            f.inicio_proceso_ms = e
                .dato("ProcessCreationTime", 9)
                .and_then(hex)
                .and_then(filetime_a_ms);
            f.ruta_modulo = texto(e.dato("ModulePath", 11));
        }
        (1002, "application hang") => {
            // AppName, AppVersion, ProcessID, StartTime, TerminationTime,
            // AppPath, ReportID...
            f.tipo = Tipo::Cuelgue;
            f.app = e.dato("AppName", 0)?.to_string();
            f.version_app = texto(e.dato("AppVersion", 1));
            f.pid = e.dato("ProcessID", 2).and_then(hex).map(|p| p as u32);
            f.inicio_proceso_ms = e.dato("StartTime", 3).and_then(hex).and_then(filetime_a_ms);
        }
        (1001, "windows error reporting") => {
            // Bucket, BucketType, EventName, Response, CabId, P1..P10.
            f.tipo = Tipo::Wer;
            let nombre = e.dato("EventName", 2)?.to_ascii_uppercase();
            let pn = |n: usize| e.dato(&format!("P{n}"), 4 + n);
            f.app = pn(1)?.to_string();
            f.version_app = texto(pn(2));
            if nombre.starts_with("APPHANG") || nombre.starts_with("MOAPPHANG") {
                f.tipo = Tipo::Cuelgue;
            } else if nombre.starts_with("BEX") {
                // BEX: P4 modulo, P5 version, P7 desplazamiento, P8 codigo.
                f.modulo = texto(pn(4));
                f.version_modulo = texto(pn(5));
                f.desplazamiento = texto(pn(7));
                f.codigo = pn(8).and_then(hex).map(|c| c as u32);
            } else if nombre.contains("CRASH") {
                // APPCRASH: P4 modulo, P5 version, P7 codigo, P8 desplazamiento.
                f.modulo = texto(pn(4));
                f.version_modulo = texto(pn(5));
                f.codigo = pn(7).and_then(hex).map(|c| c as u32);
                f.desplazamiento = texto(pn(8));
            } else {
                return None;
            }
        }
        _ => return None,
    }
    Some(f)
}

/// Lo que se mira antes del inicio de la sesion (el reloj de los eventos y
/// el de la marca no van a la par).
const ANTES_MS: u128 = 60_000;
/// Cuanto pueden distar el inicio del proceso que da Windows y el de la
/// marca (que se escribe ya arrancada la app).
const INICIO_MS: u128 = 10 * 60_000;

fn mismo_exe(app: &str, exe: &str) -> bool {
    let app = app.rsplit(['\\', '/']).next().unwrap_or(app);
    app.eq_ignore_ascii_case(exe)
}

/// **El evento de Windows de esa sesion**, si lo hay: de `exe`, con su PID
/// (y, si se sabe, el inicio de su proceso cerca del de la marca) y despues
/// de que empezara. Sin PID en la marca (la vieja), por la hora. Un 1001
/// (no lleva PID) solo si ningun 1000/1002 de otro proceso de `exe` cae a
/// la vez. Prefiere el 1000 (dice el modulo) al 1002.
pub fn casar(
    fallos: &[FalloDeWindows],
    exe: &str,
    sesion: &SesionAnterior,
    ahora_ms: u128,
) -> Option<FalloDeWindows> {
    let inicio = sesion.inicio_ms;
    let en_hora = |f: &FalloDeWindows| match (f.cuando_ms, inicio) {
        (Some(c), Some(i)) => c + ANTES_MS >= i && c <= ahora_ms + ANTES_MS,
        // Sin hora del evento no se puede decir que sea de esa sesion.
        (None, _) => false,
        (Some(c), None) => c <= ahora_ms + ANTES_MS && sesion.pid.is_some(),
    };
    let de_exe: Vec<&FalloDeWindows> = fallos.iter().filter(|f| mismo_exe(&f.app, exe)).collect();
    let es_suyo = |f: &FalloDeWindows| {
        if !en_hora(f) {
            return false;
        }
        match (f.pid, sesion.pid) {
            (Some(a), Some(b)) if a != b => false,
            (Some(_), Some(_)) => match (f.inicio_proceso_ms, inicio) {
                (Some(p), Some(i)) => p.abs_diff(i) <= INICIO_MS,
                _ => true,
            },
            // Marca vieja (sin PID): basta la hora.
            (_, None) => inicio.is_some(),
            (None, Some(_)) => false,
        }
    };
    let con_pid = |t: Tipo| {
        de_exe
            .iter()
            .copied()
            .filter(|f| f.tipo == t && f.pid.is_some() && es_suyo(f))
            .max_by_key(|f| f.cuando_ms)
            .cloned()
    };
    if let Some(f) = con_pid(Tipo::Error) {
        return Some(f);
    }
    // El 1001 de WER del mismo cierre que un 1000 ya visto dice lo mismo;
    // solo hace falta cuando falta el 1000.
    let wer = de_exe
        .iter()
        .copied()
        .filter(|f| f.tipo == Tipo::Wer && en_hora(f) && inicio.is_some())
        .filter(|w| {
            // Ningun 1000/1002 de otro proceso a la vez (seria el suyo).
            !de_exe.iter().any(|o| {
                o.tipo != Tipo::Wer
                    && o.pid.is_some()
                    && o.pid != sesion.pid
                    && match (o.cuando_ms, w.cuando_ms) {
                        (Some(a), Some(b)) => a.abs_diff(b) <= 30_000,
                        _ => false,
                    }
            })
        })
        .max_by_key(|f| f.cuando_ms)
        .cloned();
    if let Some(w) = wer.as_ref().filter(|w| w.modulo.is_some()) {
        return Some(w.clone());
    }
    con_pid(Tipo::Cuelgue).or(wer)
}

// --- El diagnostico ----------------------------------------------------------

/// **Por que se cerro**, con sus datos.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostico {
    pub causa: Causa,
    pub modulo: Option<String>,
    pub version_modulo: Option<String>,
    pub ruta_modulo: Option<String>,
    pub codigo: Option<u32>,
    pub desplazamiento: Option<String>,
    /// El motivo de un panico (con su sitio) o de un fallo nativo.
    pub motivo: Option<String>,
    /// Lo que estaba haciendo: el ultimo paso, sin su sello.
    pub ultimo_paso: Option<String>,
    /// La version de PinDesk que se cerro.
    pub version: Option<String>,
    pub cuando_ms: Option<u128>,
    pub volcado: Option<String>,
    /// De donde sale: `fallo.txt`, el evento de Windows, el rastro.
    pub origen: &'static str,
}

/// Un paso del rastro sin su sello (`2026-12-08 10:20:30 UTC texto`).
pub fn paso_sin_sello(linea: &str) -> &str {
    let l = linea.trim();
    match l.find(" UTC ") {
        Some(i) if i <= 20 => l[i + 5..].trim(),
        _ => l,
    }
}

/// Un codigo de excepcion escrito en un texto (`... 0xC0000005 ...`).
fn codigo_en(texto: &str) -> Option<u32> {
    let i = texto.find("0x")?;
    let h: String = texto[i + 2..]
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect();
    (h.len() == 8).then(|| u32::from_str_radix(&h, 16).ok())?
}

/// **El diagnostico** de una sesion que no se cerro bien, con el evento de
/// Windows que se le caso ([`casar`]). `None` si no hay nada que lo explique:
/// apagar Windows, el Administrador de tareas o el instalador, y ahi **no se
/// avisa**.
pub fn diagnosticar(
    sesion: &SesionAnterior,
    evento: Option<&FalloDeWindows>,
    exe: &str,
) -> Option<Diagnostico> {
    let paso = paso_sin_sello(&sesion.ultimo_paso);
    let mut d = Diagnostico {
        causa: Causa::Otra,
        modulo: None,
        version_modulo: None,
        ruta_modulo: None,
        codigo: None,
        desplazamiento: None,
        motivo: None,
        ultimo_paso: (!paso.is_empty()).then(|| paso.to_string()),
        version: sesion.version.clone(),
        cuando_ms: None,
        volcado: sesion.volcado.clone(),
        origen: "",
    };
    let con_evento = |d: &mut Diagnostico, f: &FalloDeWindows| {
        d.modulo = f.modulo.clone();
        d.version_modulo = f.version_modulo.clone();
        d.ruta_modulo = f.ruta_modulo.clone();
        d.desplazamiento = f.desplazamiento.clone();
        d.codigo = d.codigo.or(f.codigo);
        d.cuando_ms = d.cuando_ms.or(f.cuando_ms);
        if d.version.is_none() {
            d.version = f.version_app.clone();
        }
    };
    // 1. Lo que escribio la propia sesion en `fallo.txt`.
    if let Some(informe) = &sesion.informe {
        let linea = |etiqueta: &str| {
            informe
                .lines()
                .find_map(|l| l.strip_prefix(etiqueta))
                .map(|s| s.trim().to_string())
        };
        let motivo = linea("Motivo:").unwrap_or_default();
        d.cuando_ms = informe
            .lines()
            .next()
            .and_then(|l| l.split(" — ").nth(1))
            .and_then(crate::informe_de_fallo::leer_sello);
        if motivo.starts_with("fallo nativo") {
            d.codigo = codigo_en(&motivo);
            if let Some(f) = evento.filter(|f| f.tipo != Tipo::Cuelgue) {
                con_evento(&mut d, f);
                d.origen = "fallo.txt + registro de eventos de Windows";
            } else {
                d.origen = "fallo.txt";
            }
            d.causa = clasificar(d.modulo.as_deref(), d.codigo, exe);
        } else {
            let bajo = motivo.to_ascii_lowercase();
            d.causa = if bajo.contains("memory allocation") || bajo.contains("out of memory") {
                Causa::SinMemoria
            } else {
                Causa::Panico
            };
            d.origen = "fallo.txt";
        }
        d.motivo = Some(match linea("Donde:") {
            Some(w) => format!("{motivo} ({w})"),
            None => motivo,
        });
        return Some(d);
    }
    // 2. Lo que apunto Windows.
    if let Some(f) = evento {
        con_evento(&mut d, f);
        d.causa = match f.tipo {
            Tipo::Cuelgue => Causa::NoRespondia,
            _ => clasificar(f.modulo.as_deref(), f.codigo, exe),
        };
        d.origen = match f.tipo {
            Tipo::Error => "registro de eventos de Windows (1000 Application Error)",
            Tipo::Wer => "registro de eventos de Windows (1001 Windows Error Reporting)",
            Tipo::Cuelgue => "registro de eventos de Windows (Application Hang)",
        };
        return Some(d);
    }
    // 3. Un cuelgue propio que acabo la sesion (el ultimo paso).
    if paso.contains(SE_RINDE) {
        d.causa = Causa::CapturaColgada;
        d.origen = "rastro";
        return Some(d);
    }
    if paso.contains(NO_RESPONDE) {
        d.causa = Causa::Colgado;
        d.origen = "rastro";
        return Some(d);
    }
    // 4. Nada: apagar, Administrador de tareas, instalador. En silencio.
    None
}

/// `0xC0000005`.
pub fn codigo_en_hex(c: u32) -> String {
    format!("0x{c:08X}")
}

/// **El texto tecnico** para `fallo.txt` y el registro (en espanol, como el
/// resto del informe). `version_actual`: la que lo cuenta.
pub fn redactar(d: &Diagnostico, version_actual: &str, ahora_ms: u128) -> String {
    let mut s = format!("PinDesk — por que se cerro — {}\n", sello(ahora_ms));
    s.push_str(&format!("Causa: {}\n", d.causa.en_breve()));
    if let Some(m) = &d.modulo {
        match &d.version_modulo {
            Some(v) => s.push_str(&format!("Modulo: {m} {v}\n")),
            None => s.push_str(&format!("Modulo: {m}\n")),
        }
    }
    if let Some(r) = &d.ruta_modulo {
        s.push_str(&format!("Ruta del modulo: {r}\n"));
    }
    if let Some(c) = d.codigo {
        s.push_str(&format!(
            "Codigo: {} ({})\n",
            codigo_en_hex(c),
            crate::informe_de_fallo::nombre_de_excepcion(c)
        ));
    }
    if let Some(o) = &d.desplazamiento {
        s.push_str(&format!("Desplazamiento: {o}\n"));
    }
    if let Some(m) = &d.motivo {
        s.push_str(&format!("Motivo: {m}\n"));
    }
    if let Some(p) = &d.ultimo_paso {
        s.push_str(&format!("Estaba haciendo: {p}\n"));
    }
    if let Some(c) = d.cuando_ms {
        s.push_str(&format!("Cuando: {}\n", sello(c)));
    }
    if let Some(v) = &d.volcado {
        s.push_str(&format!("Volcado: {v}\n"));
    }
    s.push_str(&format!(
        "PinDesk que se cerro: {} · ahora: {version_actual}\n",
        d.version.as_deref().unwrap_or("?")
    ));
    s.push_str(&format!("Origen: {}\n", d.origen));
    s
}

/// **La consulta XPath** para `wevtutil qe Application /q:...`: los 1000,
/// 1001 y 1002 de los ultimos `ms` milisegundos.
pub fn consulta_xpath(ms: u128) -> String {
    format!(
        "*[System[Provider[@Name='Application Error' or @Name='Application Hang' or \
         @Name='Windows Error Reporting'] and (EventID=1000 or EventID=1001 or EventID=1002) \
         and TimeCreated[timediff(@SystemTime) <= {ms}]]]"
    )
}

/// Los milisegundos hacia atras que hay que mirar para `sesion`: desde un
/// poco antes de que empezara, con un tope de 30 dias.
pub fn ventana_ms(sesion: &SesionAnterior, ahora_ms: u128) -> u128 {
    const TOPE: u128 = 30 * 86_400_000;
    sesion
        .inicio_ms
        .map_or(TOPE, |i| ahora_ms.saturating_sub(i) + 2 * ANTES_MS)
        .min(TOPE)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const EXE: &str = "pindesk.exe";

    /// Un 1000 de verdad (Windows 11, sin nombres en los `Data`), con el
    /// controlador de AMD.
    const XML_1000: &str = "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><Provider Name='Application Error'/><EventID Qualifiers='0'>1000</EventID><Version>0</Version><Level>2</Level><Task>100</Task><Opcode>0</Opcode><Keywords>0x80000000000000</Keywords><TimeCreated SystemTime='2026-12-08T10:20:31.5123456Z'/><EventRecordID>55210</EventRecordID><Correlation/><Execution ProcessID='9876' ThreadID='4321'/><Channel>Application</Channel><Computer>OFICINA</Computer><Security/></System><EventData><Data>pindesk.exe</Data><Data>0.25.14.0</Data><Data>6756a1b2</Data><Data>amdxx64.dll</Data><Data>31.0.21001.45002</Data><Data>65f1c2d3</Data><Data>c0000005</Data><Data>00000000001a2b3c</Data><Data>0x1a2c</Data><Data>0x1db4950a1b2c3d4</Data><Data>C:\\Program Files\\PinDesk\\pindesk.exe</Data><Data>C:\\WINDOWS\\System32\\DriverStore\\FileRepository\\u0405\\amdxx64.dll</Data><Data>4c1d6a3e-1111-2222-3333-444455556666</Data><Data></Data><Data></Data></EventData></Event>";

    /// Un 1002 con nombres en los `Data` (como lo da Windows 11 24H2).
    const XML_1002: &str = "<Event xmlns=\"http://schemas.microsoft.com/win/2004/08/events/event\"><System><Provider Name=\"Application Hang\"/><EventID Qualifiers=\"0\">1002</EventID><TimeCreated SystemTime=\"2026-12-08T11:00:05Z\"/></System><EventData><Data Name=\"AppName\">pindesk.exe</Data><Data Name=\"AppVersion\">0.25.14.0</Data><Data Name=\"ProcessID\">1a2c</Data><Data Name=\"StartTime\">01db4950a1b2c3d4</Data><Data Name=\"TerminationTime\">4294967295</Data><Data Name=\"AppPath\">C:\\Program Files\\PinDesk\\pindesk.exe</Data><Data Name=\"ReportID\">abc</Data><Data Name=\"PackageFullName\"/><Data Name=\"PackageRelativeAppId\"/><Data Name=\"HangType\">Unknown</Data></EventData></Event>";

    fn sesion(pid: Option<u32>, inicio: Option<u128>) -> SesionAnterior {
        SesionAnterior {
            pid,
            inicio_ms: inicio,
            version: Some("0.25.14".into()),
            ultimo_paso: "2026-12-08 10:20:00 UTC captura: congelar monitor 1".into(),
            ..SesionAnterior::default()
        }
    }

    fn ms(t: &str) -> u128 {
        leer_hora_iso(t).unwrap()
    }

    #[test]
    fn la_hora_iso_y_el_filetime_son_de_verdad() {
        assert_eq!(leer_hora_iso("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            leer_hora_iso("2026-11-13T10:20:30.5Z"),
            Some(1_794_565_230_500)
        );
        // 1-ene-1970 en FILETIME.
        assert_eq!(filetime_a_ms(116_444_736_000_000_000), Some(0));
        assert_eq!(filetime_a_ms(0), None);
    }

    #[test]
    fn el_1000_dice_modulo_version_codigo_desplazamiento_y_pid() {
        let ev = leer_eventos(XML_1000);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].id, 1000);
        let f = interpretar(&ev[0]).expect("es un 1000");
        assert_eq!(f.tipo, Tipo::Error);
        assert_eq!(f.app, "pindesk.exe");
        assert_eq!(f.version_app.as_deref(), Some("0.25.14.0"));
        assert_eq!(f.modulo.as_deref(), Some("amdxx64.dll"));
        assert_eq!(f.version_modulo.as_deref(), Some("31.0.21001.45002"));
        assert_eq!(f.codigo, Some(0xC000_0005));
        assert_eq!(f.desplazamiento.as_deref(), Some("0x1A2B3C"));
        assert_eq!(f.pid, Some(0x1a2c));
        assert!(f.inicio_proceso_ms.is_some());
        assert!(f.ruta_modulo.unwrap().ends_with("\\amdxx64.dll"));
        assert_eq!(f.cuando_ms, Some(ms("2026-12-08T10:20:31.512Z")));
    }

    #[test]
    fn el_1002_con_nombres_dice_que_no_respondia() {
        let ev = leer_eventos(XML_1002);
        let f = interpretar(&ev[0]).expect("es un 1002");
        assert_eq!(f.tipo, Tipo::Cuelgue);
        assert_eq!(f.pid, Some(0x1a2c));
        assert_eq!(f.modulo, None);
        let s = sesion(Some(0x1a2c), Some(ms("2026-12-08T09:00:00Z")));
        let d = diagnosticar(&s, Some(&f), EXE).unwrap();
        assert_eq!(d.causa, Causa::NoRespondia);
        assert_eq!(
            d.ultimo_paso.as_deref(),
            Some("captura: congelar monitor 1")
        );
    }

    #[test]
    fn varios_eventos_seguidos_y_el_utf16_de_wevtutil() {
        let xml = format!("{XML_1000}\r\n{XML_1002}\r\n");
        assert_eq!(leer_eventos(&xml).len(), 2);
        let mut b = vec![0xFF, 0xFE];
        for u in xml.encode_utf16() {
            b.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(texto_de_salida(&b), xml);
        assert_eq!(texto_de_salida(xml.as_bytes()), xml);
        // Caso negativo: basura y un evento sin EventID no dan nada.
        assert!(leer_eventos("hola <Event>sin id</Event>").is_empty());
        assert!(leer_eventos("").is_empty());
    }

    #[test]
    fn el_1001_de_wer_appcrash_y_bex() {
        let mk = |nombre: &str, p: [&str; 8]| Evento {
            id: 1001,
            proveedor: "Windows Error Reporting".into(),
            cuando_ms: Some(1),
            datos: ["123", "4", nombre, "No disponible", "0"]
                .iter()
                .chain(p.iter())
                .map(|v| (None, v.to_string()))
                .collect(),
        };
        let a = interpretar(&mk(
            "APPCRASH",
            [
                "pindesk.exe",
                "0.25.14.0",
                "x",
                "ntdll.dll",
                "10.0.26100.1",
                "y",
                "c0000374",
                "00000000000a1b2c",
            ],
        ))
        .unwrap();
        assert_eq!(a.modulo.as_deref(), Some("ntdll.dll"));
        assert_eq!(a.codigo, Some(0xC000_0374));
        let b = interpretar(&mk(
            "BEX64",
            [
                "pindesk.exe",
                "0.25.14.0",
                "x",
                "pindesk.exe",
                "0.25.14.0",
                "y",
                "0000000000123456",
                "c0000409",
            ],
        ))
        .unwrap();
        assert_eq!(b.codigo, Some(0xC000_0409));
        assert_eq!(b.desplazamiento.as_deref(), Some("0000000000123456"));
        // Caso negativo: otro informe de WER (p. ej. un controlador) no.
        assert!(interpretar(&mk("LiveKernelEvent", ["141"; 8])).is_none());
    }

    #[test]
    fn se_casa_por_pid_y_hora_y_no_con_otro_proceso() {
        let f = interpretar(&leer_eventos(XML_1000)[0]).unwrap();
        let inicio = f.inicio_proceso_ms.unwrap() + 3_000;
        let ahora = ms("2026-12-08T12:00:00Z");
        let suya = sesion(Some(0x1a2c), Some(inicio));
        assert_eq!(
            casar(std::slice::from_ref(&f), EXE, &suya, ahora),
            Some(f.clone())
        );
        // Otro PID: no es suyo.
        let otra = sesion(Some(0x9999), Some(inicio));
        assert_eq!(casar(std::slice::from_ref(&f), EXE, &otra, ahora), None);
        // Mismo PID (reutilizado) pero de otra sesion mas tarde: no.
        let tarde = sesion(Some(0x1a2c), Some(ms("2026-12-08T11:00:00Z")));
        assert_eq!(casar(std::slice::from_ref(&f), EXE, &tarde, ahora), None);
        // Otro programa: no.
        assert_eq!(
            casar(std::slice::from_ref(&f), "otro.exe", &suya, ahora),
            None
        );
        // El 1000 gana al 1002 del mismo proceso.
        let h = interpretar(&leer_eventos(XML_1002)[0]).unwrap();
        let ambos = [h.clone(), f.clone()];
        assert_eq!(casar(&ambos, EXE, &suya, ahora).unwrap().tipo, Tipo::Error);
    }

    #[test]
    fn con_la_marca_vieja_se_casa_por_la_hora() {
        let f = interpretar(&leer_eventos(XML_1000)[0]).unwrap();
        let ahora = ms("2026-12-08T12:00:00Z");
        let vieja = sesion(None, Some(ms("2026-12-08T10:00:00Z")));
        assert!(casar(std::slice::from_ref(&f), EXE, &vieja, ahora).is_some());
        // Caso negativo: el evento es de antes de que empezara.
        let despues = sesion(None, Some(ms("2026-12-08T11:30:00Z")));
        assert!(casar(std::slice::from_ref(&f), EXE, &despues, ahora).is_none());
        // Sin hora de inicio no se casa nada.
        assert!(casar(std::slice::from_ref(&f), EXE, &sesion(None, None), ahora).is_none());
    }

    #[test]
    fn el_1001_solo_si_no_es_de_otro_proceso() {
        let inicio = ms("2026-12-08T10:00:00Z");
        let ahora = ms("2026-12-08T12:00:00Z");
        let wer = FalloDeWindows {
            tipo: Tipo::Wer,
            cuando_ms: Some(ms("2026-12-08T10:20:33Z")),
            app: "pindesk.exe".into(),
            version_app: None,
            modulo: Some("ntdll.dll".into()),
            version_modulo: None,
            codigo: Some(0xC000_0374),
            desplazamiento: None,
            pid: None,
            inicio_proceso_ms: None,
            ruta_modulo: None,
        };
        let s = sesion(Some(0x1a2c), Some(inicio));
        assert_eq!(
            casar(std::slice::from_ref(&wer), EXE, &s, ahora),
            Some(wer.clone())
        );
        // El 1000 de otro proceso a la vez: ese WER es del otro.
        let mut otro = interpretar(&leer_eventos(XML_1000)[0]).unwrap();
        otro.pid = Some(0x7777);
        assert_eq!(casar(&[wer, otro], EXE, &s, ahora), None);
    }

    #[test]
    fn cada_modulo_y_codigo_tiene_su_causa() {
        let c = |m: &str, k: u32| clasificar(Some(m), Some(k), EXE);
        assert_eq!(c("amdxx64.dll", 0xC000_0005), Causa::Grafica);
        assert_eq!(c("atiumd6a.dll", 0xC000_0005), Causa::Grafica);
        assert_eq!(c("aticfx64.dll", 0xC000_0005), Causa::Grafica);
        assert_eq!(c("nvwgf2umx.dll", 0xC000_0005), Causa::Grafica);
        assert_eq!(c("igd10iumd64.dll", 0xC000_0005), Causa::Grafica);
        assert_eq!(c("d3d11.dll", 0xC000_0005), Causa::Grafica);
        assert_eq!(c("DXGI.dll", 0xC000_0005), Causa::Grafica);
        assert_eq!(c("d3d12core.dll", 0xC000_0005), Causa::Grafica);
        assert_eq!(
            c("EmbeddedBrowserWebView.dll", 0xC000_0005),
            Causa::MotorWeb
        );
        assert_eq!(c("msedge.dll", 0xC000_0409), Causa::MotorWeb);
        assert_eq!(c("ntdll.dll", 0xC000_0374), Causa::MemoriaDanada);
        assert_eq!(c("amdxx64.dll", 0xC000_00FD), Causa::PilaDesbordada);
        assert_eq!(c("ucrtbase.dll", 0xC000_0409), Causa::CierreDeSeguridad);
        assert_eq!(c("pindesk.exe", 0xC000_0409), Causa::CierreDeSeguridad);
        assert_eq!(c("ntdll.dll", 0xC000_0005), Causa::AccesoAMemoria);
        assert_eq!(c("kernelbase.dll", 0xC000_0017), Causa::SinMemoria);
        assert_eq!(c("KERNELBASE.dll", 0xE06D_7363), Causa::ExcepcionCpp);
        assert_eq!(c("AudioSes.dll", 0xC000_0005), Causa::Sonido);
        assert_eq!(c("TextInputFramework.dll", 0xC000_0005), Causa::Teclado);
        assert_eq!(c("windows.storage.dll", 0xC000_0005), Causa::Explorador);
        assert_eq!(c("PinDesk.exe", 0xC000_0096), Causa::DentroDePinDesk);
        // Caso negativo: un modulo cualquiera con un codigo raro no se
        // disfraza de otra cosa.
        assert_eq!(c("raro.dll", 0x1234_5678), Causa::Otra);
        // «igloo» empieza por «ig» pero no es de Intel.
        assert_eq!(c("igloo.dll", 0x1234_5678), Causa::Otra);
    }

    #[test]
    fn cada_causa_tiene_su_clave() {
        let mut claves: Vec<&str> = Causa::TODAS.iter().map(|c| c.clave()).collect();
        claves.sort();
        claves.dedup();
        assert_eq!(claves.len(), Causa::TODAS.len());
    }

    #[test]
    fn sin_evidencia_no_hay_aviso() {
        // Apagar Windows, el Administrador de tareas, el instalador: la
        // sesion no cerro, pero ni informe, ni evento, ni cuelgue.
        let s = sesion(Some(1), Some(1));
        assert_eq!(diagnosticar(&s, None, EXE), None);
        // Un cuelgue del que se salio tampoco.
        let mut r = s.clone();
        r.ultimo_paso = "2026-12-08 10:20:00 UTC la interfaz vuelve a responder tras 7 s".into();
        assert_eq!(diagnosticar(&r, None, EXE), None);
    }

    #[test]
    fn un_cuelgue_que_acabo_la_sesion_se_ve_en_el_rastro() {
        let mut s = sesion(Some(1), Some(1));
        s.ultimo_paso = "2026-12-08 10:20:00 UTC la interfaz no responde (5 s)".into();
        assert_eq!(diagnosticar(&s, None, EXE).unwrap().causa, Causa::Colgado);
        s.ultimo_paso = "2026-12-08 10:20:00 UTC chat: no responde (5 s)".into();
        assert_eq!(diagnosticar(&s, None, EXE).unwrap().causa, Causa::Colgado);
        s.ultimo_paso =
            "2026-12-08 10:20:15 UTC colgado 20 s con la captura encima de todo: PinDesk sale"
                .into();
        assert_eq!(
            diagnosticar(&s, None, EXE).unwrap().causa,
            Causa::CapturaColgada
        );
    }

    #[test]
    fn el_informe_propio_va_primero_y_se_completa_con_windows() {
        let mut s = sesion(Some(0x1a2c), Some(1));
        s.informe = Some(
            "PinDesk crash — 2026-12-08 10:20:31 UTC\nPinDesk 0.25.14 · windows x86_64\nHilo: principal\nMotivo: fallo nativo 0xC0000005 (acceso a memoria no valida) en 0x7FFA12345678\n"
                .into(),
        );
        let f = interpretar(&leer_eventos(XML_1000)[0]).unwrap();
        let d = diagnosticar(&s, Some(&f), EXE).unwrap();
        assert_eq!(d.causa, Causa::Grafica);
        assert_eq!(d.modulo.as_deref(), Some("amdxx64.dll"));
        assert_eq!(d.codigo, Some(0xC000_0005));
        let sin = diagnosticar(&s, None, EXE).unwrap();
        assert_eq!(sin.causa, Causa::AccesoAMemoria);
        // Un panico: su motivo y su sitio.
        s.informe = Some(
            "PinDesk crash — 2026-12-08 10:20:31 UTC\nDonde: apps/pindesk/src/x.rs:1:2\nMotivo: indice fuera de rango\n"
                .into(),
        );
        let p = diagnosticar(&s, Some(&f), EXE).unwrap();
        assert_eq!(p.causa, Causa::Panico);
        assert_eq!(
            p.motivo.as_deref(),
            Some("indice fuera de rango (apps/pindesk/src/x.rs:1:2)")
        );
        let t = redactar(&p, "0.25.15", 0);
        assert!(t.contains("Causa: error interno de PinDesk"));
        assert!(t.contains("Estaba haciendo: captura: congelar monitor 1"));
        assert!(t.contains("PinDesk que se cerro: 0.25.14 · ahora: 0.25.15"));
        // Lo que se anexa a `fallo.txt` no parece un fallo de verdad.
        assert!(!crate::informe_de_fallo::es_de_la_sesion(&t, 0));
    }

    #[test]
    fn el_texto_tecnico_lleva_modulo_codigo_y_desplazamiento() {
        let f = interpretar(&leer_eventos(XML_1000)[0]).unwrap();
        let d = diagnosticar(&sesion(Some(0x1a2c), Some(1)), Some(&f), EXE).unwrap();
        let t = redactar(&d, "0.25.14", 0);
        assert!(t.contains("Modulo: amdxx64.dll 31.0.21001.45002"));
        assert!(t.contains("Codigo: 0xC0000005 (acceso a memoria no valida)"));
        assert!(t.contains("Desplazamiento: 0x1A2B3C"));
        assert!(t.contains("Causa: el controlador de la tarjeta grafica"));
    }

    #[test]
    fn la_consulta_mira_desde_el_inicio_de_la_sesion() {
        let s = sesion(Some(1), Some(1_000_000));
        assert_eq!(ventana_ms(&s, 1_000_000 + 5_000), 5_000 + 2 * ANTES_MS);
        assert_eq!(ventana_ms(&sesion(None, None), 0), 30 * 86_400_000);
        let q = consulta_xpath(1234);
        assert!(q.contains("timediff(@SystemTime) <= 1234"));
        assert!(q.contains("EventID=1002"));
        assert_eq!(
            paso_sin_sello("2026-12-08 10:20:00 UTC abre Ajustes"),
            "abre Ajustes"
        );
        assert_eq!(paso_sin_sello("suelto"), "suelto");
    }
}
