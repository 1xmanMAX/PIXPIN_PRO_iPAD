//! # Editar un archivo del chat en otra aplicacion y que vuelva con la marca «Editado»
//!
//! Lo de `guardados/UniversalEditor.kt` de PinDesk Android 0.223 (e62cbbcb;
//! el usuario: «PinDesk se enfoca en ver; lo edito alli y cada cambio que
//! guardo vuelve a PinDesk. Y una marca como la de escaneado, que diga
//! Editado»). En Android «Universal Editor» es otra aplicacion del telefono
//! (`app.universaleditor.suite`) a la que se le pasa el `content://` del
//! archivo con permiso de escribir; no hay version de escritorio con ese
//! contrato. En el PC lo mismo es **«Editar en Word / Excel / el Bloc de
//! notas…»**: el archivo del mensaje, **el de verdad** (nunca una copia), con
//! la aplicacion que Windows tiene para editarlo. Esa aplicacion guarda
//! encima del mismo archivo y PinDesk se entera mirandolo.
//!
//! Aqui, lo que no necesita Windows (y se prueba en cualquier sistema):
//!
//! - Que se puede editar fuera ([`se_puede`], [`EXTENSIONES`]).
//! - La marca: `"editado": {"app", "fecha", "veces"}` en el mensaje, la misma
//!   que escribe el movil ([`Editado`], [`de`], [`con_cambio`]). El PC la
//!   guarda en el `resto` del mensaje, asi que viaja tal cual.
//! - Lo que esta abierto fuera ([`Abierto`]), apuntado en
//!   `<raiz>/sincro/editando-fuera.txt` (no viaja: `sincro/` no se manda),
//!   y **la vuelta** ([`revisar`]): hora y peso del archivo frente a lo
//!   apuntado y, si cambiaron, la huella; si es otra, el mensaje lleva la
//!   marca y su peso nuevo. Guardar lo mismo no cuenta.
//!
//! Lo apuntado se deja de mirar pasado un dia sin cambios ([`VIGENCIA_MS`]),
//! si se borra el mensaje o si su archivo ya no esta: asi un archivo que
//! llegue luego de otro aparato no se toma por una edicion.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cuaderno::{Clase, Mensaje};

/// La clave de la marca en el JSON del mensaje (la del movil).
pub const CLAVE: &str = "editado";

/// **Lo que se ofrece editar fuera**: lo que la aplicacion de siempre del
/// PC guarda de vuelta en su mismo formato. Las del movil (Word, Excel,
/// PowerPoint, Markdown, texto, CSV/TSV y HTML) mas las de Office y
/// OpenDocument antiguas y el RTF, que en el PC si se guardan igual.
///
/// **Desde Android 0.280 (item 326, `3d27a8eb`, `c4637392`, `456a847e`,
/// `bbb519fb`)**, como alli: fotos, PDF, planos, el IFC, MS Project,
/// Primavera, BC3 y los modelos de ETABS, SAP2000, SAFE, CSiBridge y STAAD
/// en texto. En el movil algunos vuelven «como copia» (un `.dwg` como
/// `.dxf`, un `.mpp` como XML) porque Universal Editor no los escribe; en el
/// PC los abre su programa (Paint o Fotos, Acrobat, AutoCAD, MS Project,
/// Primavera, ETABS…), que guarda encima en el mismo formato, asi que todos
/// vuelven al mismo archivo.
pub const EXTENSIONES: &[&str] = &[
    // Documentos, hojas y presentaciones.
    "docx", "xlsx", "xlsm", "pptx", "doc", "xls", "ppt", "odt", "ods", "odp", "rtf", "md",
    "markdown", "txt", "csv", "tsv", "html", "htm", // Fotos.
    "jpg", "jpeg", "jpe", "jfif", "png", "webp", "gif", "bmp", "tif", "tiff", "heic", "heif",
    // PDF y planos.
    "pdf", "dxf", "dwg", "ifc", "ifczip", // Cronogramas y presupuestos.
    "mpp", "mpt", "mpx", "xml", "xer", "bc3", // Modelos estructurales en texto.
    "e2k", "$et", "s2k", "$2k", "f2k", "$sf", "b2k", "$br", "std",
];

/// **Las fotos** de [`EXTENSIONES`]: un mensaje de foto ([`Clase::Imagen`])
/// solo se ofrece con una de estas.
pub const FOTOS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "webp", "gif", "bmp", "tif", "tiff", "heic", "heif",
];

/// Lo que no se toca en un dia ya no se esta editando.
pub const VIGENCIA_MS: i64 = 24 * 60 * 60 * 1000;
/// Lo mas que se apunta.
pub const MAXIMO: usize = 30;

/// La extension de una ruta o un nombre, en minusculas ("" si no tiene).
pub fn extension(ruta: &str) -> String {
    let nombre = ruta.rsplit(['/', '\\']).next().unwrap_or(ruta);
    match nombre.rsplit_once('.') {
        Some((antes, ext)) if !antes.is_empty() => ext.to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// Si un archivo con esta ruta (la del disco: con esa extension lo abre su
/// aplicacion) se edita fuera.
pub fn se_edita(ruta: &Path) -> bool {
    EXTENSIONES.contains(&extension(&ruta.to_string_lossy()).as_str())
}

/// **Si el menu de `m` lleva «Editar en…»**: un archivo del chat con ruta
/// de un formato de [`EXTENSIONES`] (por su ruta o, si llego del movil sin
/// extension, por su nombre). Si el archivo ya no esta, se dice al pulsarlo.
pub fn se_puede(m: &Mensaje) -> bool {
    let lista = match m.clase {
        Some(Clase::Archivo) => EXTENSIONES,
        // Una foto del chat (Android `3d27a8eb`): solo las de [`FOTOS`].
        Some(Clase::Imagen) => FOTOS,
        _ => return false,
    };
    m.ruta.as_deref().is_some_and(|r| !r.trim().is_empty())
        && [m.ruta.as_deref().unwrap_or(""), m.nombre.as_str()]
            .iter()
            .any(|r| lista.contains(&extension(r).as_str()))
}

/// **La marca de un archivo editado fuera**: con que aplicacion (su nombre,
/// para ensenarlo), cuando volvio el ultimo cambio (ms UTC) y cuantas veces
/// volvio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Editado {
    pub app: String,
    pub fecha: i64,
    #[serde(default = "una")]
    pub veces: u32,
}

fn una() -> u32 {
    1
}

/// La marca de `m`, si la lleva (lo que no se entienda no cuenta).
pub fn de(m: &Mensaje) -> Option<Editado> {
    m.resto
        .get(CLAVE)
        .filter(|v| v.is_object())
        .and_then(|v| serde_json::from_value(v.clone()).ok())
}

/// **El mensaje tras volver un cambio**: la marca (una vez mas, a esta hora,
/// con esta aplicacion) y el peso nuevo. La ruta no cambia: se guardo
/// encima. Al cambiar el mensaje, la sincronizacion lo manda; el archivo va
/// por su cuenta, porque su huella cambio.
pub fn con_cambio(m: &mut Mensaje, ahora: i64, bytes: i64, app: &str) {
    let veces = de(m).map_or(0, |e| e.veces) + 1;
    let e = Editado {
        app: app.to_string(),
        fecha: ahora,
        veces,
    };
    if let Ok(v) = serde_json::to_value(e) {
        m.resto.insert(CLAVE.into(), v);
    }
    m.bytes = bytes;
}

// ---------------------------------------------------------------- lo abierto

/// **Un archivo abierto en otra aplicacion**: de que chat y mensaje, cual
/// (la ruta del disco), con que aplicacion y como estaba al salir de aqui (o
/// la ultima vez que se vio cambiar): hora de modificacion (ms), peso y
/// huella. `desde`: cuando se abrio o volvio su ultimo cambio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abierto {
    pub ficha: String,
    pub mensaje: String,
    pub ruta: PathBuf,
    pub app: String,
    pub modificado: i64,
    pub peso: u64,
    pub huella: String,
    pub desde: i64,
}

/// **Si el archivo cambio** desde `antes`: misma hora y mismo peso, no (sin
/// leerlo); si no, la huella nueva si es otra. `huella` solo se calcula
/// entonces; `None` (no se pudo leer: la otra aplicacion lo tiene a medio
/// escribir) es «aun no».
pub fn cambio(
    antes: &Abierto,
    modificado: i64,
    peso: u64,
    huella: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if modificado == antes.modificado && peso == antes.peso {
        return None;
    }
    huella().filter(|h| *h != antes.huella)
}

pub fn caducado(a: &Abierto, ahora: i64) -> bool {
    ahora - a.desde > VIGENCIA_MS
}

/// Lista ↔ texto: una linea por archivo, campos con tabulador.
pub fn a_texto(l: &[Abierto]) -> String {
    l.iter()
        .map(|a| {
            [
                a.ficha.clone(),
                a.mensaje.clone(),
                a.ruta.to_string_lossy().to_string(),
                a.app.clone(),
                a.modificado.to_string(),
                a.peso.to_string(),
                a.huella.clone(),
                a.desde.to_string(),
            ]
            .map(|c| c.replace(['\t', '\n', '\r'], " "))
            .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Lo escrito con [`a_texto`]; una linea rota no se lleva las demas.
pub fn de_texto(s: &str) -> Vec<Abierto> {
    s.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() != 8 {
                return None;
            }
            Some(Abierto {
                ficha: p[0].into(),
                mensaje: p[1].into(),
                ruta: PathBuf::from(p[2]),
                app: p[3].into(),
                modificado: p[4].parse().ok()?,
                peso: p[5].parse().ok()?,
                huella: p[6].into(),
                desde: p[7].parse().ok()?,
            })
        })
        .collect()
}

/// Apunta `a` (sustituye lo del mismo mensaje), y como mucho los
/// [`MAXIMO`] mas recientes.
pub fn apuntar(l: &mut Vec<Abierto>, a: Abierto) {
    l.retain(|x| !(x.ficha == a.ficha && x.mensaje == a.mensaje));
    l.push(a);
    l.sort_by_key(|x| std::cmp::Reverse(x.desde));
    l.truncate(MAXIMO);
}

// ---------------------------------------------------------------- en el disco

/// Donde se apunta lo abierto (no viaja).
pub fn archivo(raiz: &Path) -> PathBuf {
    raiz.join("sincro").join("editando-fuera.txt")
}

/// Lo apuntado (vacio si nada).
pub fn leer(raiz: &Path) -> Vec<Abierto> {
    std::fs::read_to_string(archivo(raiz))
        .map(|t| de_texto(&t))
        .unwrap_or_default()
}

fn escribir(raiz: &Path, l: &[Abierto]) -> std::io::Result<()> {
    let f = archivo(raiz);
    if l.is_empty() {
        return match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(c) = f.parent() {
        std::fs::create_dir_all(c)?;
    }
    let t = f.with_extension("tmp");
    std::fs::write(&t, a_texto(l) + "\n")?;
    std::fs::rename(&t, &f)
}

/// La hora de modificacion (ms) y el peso de un archivo.
pub fn estado(ruta: &Path) -> Option<(i64, u64)> {
    let m = std::fs::metadata(ruta).ok().filter(|m| m.is_file())?;
    let t = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    Some((t, m.len()))
}

/// La huella de un archivo (SHA-256); `None` si no se puede leer.
pub fn huella(ruta: &Path) -> Option<String> {
    std::fs::read(ruta)
        .ok()
        .map(|b| pindesk_sincro::canonico::sha256_hex(&b))
}

/// **Al abrirlo fuera**: apunta como esta ahora el archivo de `mensaje`.
pub fn abierto(
    raiz: &Path,
    ficha: &str,
    mensaje: &str,
    ruta: &Path,
    app: &str,
    ahora: i64,
) -> std::io::Result<()> {
    let (modificado, peso) = estado(ruta)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "el archivo no esta"))?;
    let mut l = leer(raiz);
    apuntar(
        &mut l,
        Abierto {
            ficha: ficha.into(),
            mensaje: mensaje.into(),
            ruta: ruta.to_path_buf(),
            app: app.into(),
            modificado,
            peso,
            huella: huella(ruta).unwrap_or_default(),
            desde: ahora,
        },
    );
    escribir(raiz, &l)
}

/// Lo que volvio de fuera en una [`revisar`]: el chat, el mensaje como
/// quedo y con que aplicacion.
#[derive(Debug, Clone)]
pub struct Vuelta {
    pub ficha: String,
    pub mensaje: Mensaje,
    pub app: String,
}

/// **Mira lo abierto fuera** y pone la marca a lo que cambio (en su
/// cuaderno, con el cerrojo: `cuaderno::cambiar`). Lo caducado, lo que ya
/// no esta y lo de mensajes borrados se deja de mirar. Barato si nada
/// cambio: solo la hora y el peso de cada archivo.
pub fn revisar(raiz: &Path, ahora: i64) -> Vec<Vuelta> {
    let antes = leer(raiz);
    if antes.is_empty() {
        return Vec::new();
    }
    let mut quedan = Vec::with_capacity(antes.len());
    let mut vueltas = Vec::new();
    for mut a in antes.iter().cloned() {
        let Some((modificado, peso)) = estado(&a.ruta) else {
            continue;
        };
        let mut leida = None;
        let Some(nueva) = cambio(&a, modificado, peso, || {
            leida = huella(&a.ruta);
            leida.clone()
        }) else {
            // Tocado sin cambiar (guardar lo mismo): se apunta la hora y el
            // peso nuevos para no volver a leerlo en cada vuelta.
            if leida.is_some() {
                (a.modificado, a.peso) = (modificado, peso);
            }
            if !caducado(&a, ahora) {
                quedan.push(a);
            }
            continue;
        };
        // Lo que PinDesk tenia abierto o pintado de este archivo (la
        // miniatura del chat, un visor) ya es lo de antes: fuera (Android
        // `40b700b0`; sin esto salia la chapa pero se veia lo viejo). Vale
        // aunque fecha y peso coincidieran: aqui se comparo la huella.
        pindesk_sistema::al_dia::olvidar(&a.ruta);
        let carpeta = crate::almacen::carpeta(raiz, &a.ficha);
        let hecho = crate::cuaderno::cambiar(&carpeta, &a.mensaje, |m| {
            con_cambio(m, ahora, peso as i64, &a.app);
            true
        });
        match hecho {
            Ok(Some(m)) => {
                vueltas.push(Vuelta {
                    ficha: a.ficha.clone(),
                    mensaje: m,
                    app: a.app.clone(),
                });
                (a.modificado, a.peso, a.huella, a.desde) = (modificado, peso, nueva, ahora);
                quedan.push(a);
            }
            // El mensaje ya no esta: se deja de mirar.
            Ok(None) => {}
            // No se pudo escribir el cuaderno: se vuelve a probar luego.
            Err(_) => quedan.push(a),
        }
    }
    if quedan != antes {
        let _ = escribir(raiz, &quedan);
    }
    vueltas
}

/// **El mensaje de un archivo abierto en un visor** («Editar» desde el
/// propio visor, Android 326): el chat y el mensaje cuyo archivo de verdad
/// es `ruta` y se edita fuera ([`se_puede`]); `None` si no es de ningun
/// chat (entonces se edita sin traer la marca). Solo se desmenuzan las
/// lineas que nombran el archivo.
pub fn mensaje_del_archivo(raiz: &Path, ruta: &Path) -> Option<(String, Mensaje)> {
    let tallo = ruta.file_stem()?.to_string_lossy().to_string();
    if tallo.is_empty() {
        return None;
    }
    let igual = |otra: &Path| match (std::fs::canonicalize(ruta), std::fs::canonicalize(otra)) {
        (Ok(a), Ok(b)) => a == b,
        _ => ruta
            .to_string_lossy()
            .eq_ignore_ascii_case(&otra.to_string_lossy()),
    };
    let proyectos = std::fs::read_dir(raiz.join("proyectos")).ok()?;
    for p in proyectos.flatten() {
        let ficha = p.file_name().to_string_lossy().to_string();
        let Ok(texto) = std::fs::read_to_string(p.path().join("guardados.jsonl")) else {
            continue;
        };
        for linea in texto.lines().filter(|l| l.contains(&tallo)) {
            let Ok(m) = serde_json::from_str::<Mensaje>(linea) else {
                continue;
            };
            if !se_puede(&m) {
                continue;
            }
            let Some(real) = m
                .ruta
                .as_deref()
                .and_then(|r| crate::vista::ruta_real(raiz, &ficha, r))
            else {
                continue;
            };
            let real = crate::vista::con_la_extension_del_nombre(raiz, real, &m.nombre);
            if igual(&real) {
                return Some((ficha, m));
            }
        }
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn archivo_de(nombre: &str, ruta: Option<&str>) -> Mensaje {
        Mensaje {
            id: "m1".into(),
            clase: Some(Clase::Archivo),
            nombre: nombre.into(),
            ruta: ruta.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn el_mensaje_del_archivo_de_un_visor() {
        let raiz =
            std::env::temp_dir().join(format!("pindesk-editado-visor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let chat = raiz.join("proyectos").join("p1");
        std::fs::create_dir_all(chat.join("adjuntos")).unwrap();
        std::fs::write(chat.join("adjuntos").join("a.docx"), b"x").unwrap();
        std::fs::write(chat.join("adjuntos").join("n.txt"), b"x").unwrap();
        let m = archivo_de("Informe.docx", Some("adjuntos/a.docx"));
        let mut nota = archivo_de("n.txt", Some("adjuntos/n.txt"));
        nota.id = "m2".into();
        nota.clase = Some(Clase::Nota);
        let lineas = [
            serde_json::to_string(&m).unwrap(),
            serde_json::to_string(&nota).unwrap(),
        ]
        .join("\n");
        std::fs::write(chat.join("guardados.jsonl"), lineas).unwrap();
        let (ficha, hallado) =
            mensaje_del_archivo(&raiz, &chat.join("adjuntos").join("a.docx")).unwrap();
        assert_eq!((ficha.as_str(), hallado.id.as_str()), ("p1", "m1"));
        // Caso negativo: una nota (no se edita fuera) y un archivo de fuera.
        assert!(mensaje_del_archivo(&raiz, &chat.join("adjuntos").join("n.txt")).is_none());
        assert!(mensaje_del_archivo(&raiz, &raiz.join("otro.docx")).is_none());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn se_ofrece_para_lo_que_se_guarda_de_vuelta_igual() {
        assert!(se_puede(&archivo_de(
            "Informe.docx",
            Some("adjuntos/a.docx")
        )));
        assert!(se_puede(&archivo_de(
            "Cuentas.XLSX",
            Some("adjuntos/b.xlsx")
        )));
        assert!(se_puede(&archivo_de("notas.md", Some("adjuntos/n.md"))));
        // Del movil sin extension: vale por su nombre.
        assert!(se_puede(&archivo_de("datos.csv", Some("adjuntos/x.bin"))));
        // Desde 0.280 (item 326): PDF, fotos, planos, IFC, Project,
        // Primavera, BC3 y los modelos estructurales en texto.
        for n in [
            "Tesis.pdf",
            "foto.png",
            "Planta.dwg",
            "Planta.dxf",
            "Edificio.ifc",
            "Plan.mpp",
            "Obra.xer",
            "Presupuesto.bc3",
            "Modelo.e2k",
            "Modelo.$et",
            "Puente.std",
        ] {
            assert!(
                se_puede(&archivo_de(n, Some(&format!("adjuntos/{n}")))),
                "{n}"
            );
        }
        let mut foto = archivo_de("IMG_0042.HEIC", Some("adjuntos/i.heic"));
        foto.clase = Some(Clase::Imagen);
        assert!(se_puede(&foto));
        // Caso negativo: una foto que no es foto, lo binario de los modelos,
        // sin ruta, una nota.
        foto.nombre = "x.pdf".into();
        foto.ruta = Some("adjuntos/x.pdf".into());
        assert!(
            !se_puede(&foto),
            "un mensaje de foto solo con extension de foto"
        );
        assert!(!se_puede(&archivo_de("Modelo.edb", Some("adjuntos/m.edb"))));
        assert!(!se_puede(&archivo_de("Informe.docx", None)));
        let mut nota = archivo_de("Informe.docx", Some("a.docx"));
        nota.clase = Some(Clase::Nota);
        assert!(!se_puede(&nota));
        assert!(se_edita(Path::new("C:\\x\\Informe.DOCX")));
        assert!(!se_edita(Path::new("C:\\x\\Informe.bin")));
        assert_eq!(extension(".bashrc"), "");
    }

    #[test]
    fn la_marca_es_la_del_movil_y_cuenta_las_veces() {
        let mut m = archivo_de("Informe.docx", Some("a.docx"));
        assert_eq!(de(&m), None);
        con_cambio(&mut m, 1_000, 2_048, "Microsoft Word");
        assert_eq!(
            de(&m),
            Some(Editado {
                app: "Microsoft Word".into(),
                fecha: 1_000,
                veces: 1
            })
        );
        assert_eq!(m.bytes, 2_048);
        con_cambio(&mut m, 2_000, 4_096, "Microsoft Word");
        assert_eq!(de(&m).map(|e| (e.fecha, e.veces)), Some((2_000, 2)));
        // Lo que escribe el movil se lee igual (sin «veces», una).
        let movil: Mensaje = serde_json::from_str(
            r#"{"id":"x","cuando":1,"clase":"ARCHIVO","nombre":"a.docx","ruta":"a.docx",
                "editado":{"app":"Universal Editor","fecha":1763119920000}}"#,
        )
        .unwrap();
        assert_eq!(
            de(&movil).map(|e| (e.app, e.veces)),
            Some(("Universal Editor".into(), 1))
        );
        let vuelta = serde_json::to_value(&m).unwrap();
        assert_eq!(vuelta["editado"]["veces"], 2);
        // Caso negativo: lo que no es un objeto no es marca.
        m.resto.insert(CLAVE.into(), serde_json::json!(true));
        assert_eq!(de(&m), None);
    }

    #[test]
    fn cambio_solo_si_la_huella_es_otra() {
        let a = Abierto {
            ficha: "p".into(),
            mensaje: "m".into(),
            ruta: "x".into(),
            app: "W".into(),
            modificado: 10,
            peso: 5,
            huella: "h1".into(),
            desde: 0,
        };
        // Misma hora y peso: ni se lee.
        assert_eq!(cambio(&a, 10, 5, || panic!("no se lee")), None);
        // Tocado sin cambiar (guardar lo mismo): no cuenta.
        assert_eq!(cambio(&a, 11, 5, || Some("h1".into())), None);
        // Sin poder leerlo aun: no cuenta todavia.
        assert_eq!(cambio(&a, 11, 6, || None), None);
        assert_eq!(cambio(&a, 11, 6, || Some("h2".into())), Some("h2".into()));
        assert!(!caducado(&a, VIGENCIA_MS));
        assert!(caducado(&a, VIGENCIA_MS + 1));
    }

    #[test]
    fn lo_apuntado_se_guarda_y_se_lee_igual() {
        let mut l = Vec::new();
        for k in 0..(MAXIMO + 5) {
            apuntar(
                &mut l,
                Abierto {
                    ficha: "p".into(),
                    mensaje: format!("m{k}"),
                    ruta: PathBuf::from(format!("C:\\datos\\a {k}.docx")),
                    app: "Microsoft Word".into(),
                    modificado: k as i64,
                    peso: 7,
                    huella: "ab".into(),
                    desde: k as i64,
                },
            );
        }
        assert_eq!(l.len(), MAXIMO);
        assert_eq!(l[0].mensaje, format!("m{}", MAXIMO + 4));
        // El mismo mensaje sustituye al de antes.
        let mut otra = l[3].clone();
        otra.desde = 999;
        apuntar(&mut l, otra.clone());
        assert_eq!(l.len(), MAXIMO);
        assert_eq!(l[0], otra);
        let texto = a_texto(&l);
        assert_eq!(de_texto(&texto), l);
        // Una linea rota no se lleva las demas.
        let roto = format!("basura\n{texto}\nx\ty");
        assert_eq!(de_texto(&roto).len(), MAXIMO);
    }

    /// **La vuelta entera** con un cuaderno y un archivo de verdad: abrir,
    /// guardar lo mismo (nada), guardar otra cosa (la marca y el peso), el
    /// mensaje borrado (se deja de mirar).
    #[test]
    fn lo_guardado_fuera_vuelve_con_la_marca() {
        let raiz = std::env::temp_dir().join(format!(
            "pindesk-editado-fuera-{}-{}",
            std::process::id(),
            pindesk_sincro::canonico::sha256_hex(
                format!("{:?}", std::time::Instant::now()).as_bytes()
            )
            .get(..8)
            .unwrap_or("x")
        ));
        let _ = std::fs::remove_dir_all(&raiz);
        let carpeta = crate::almacen::carpeta(&raiz, "p1");
        std::fs::create_dir_all(&carpeta).unwrap();
        let doc = carpeta.join("Informe.txt");
        std::fs::write(&doc, "hola").unwrap();
        let mut m = archivo_de("Informe.txt", Some("Informe.txt"));
        m.bytes = 4;
        crate::cuaderno::anadir(&carpeta, &m).unwrap();
        assert!(revisar(&raiz, 0).is_empty());
        abierto(&raiz, "p1", "m1", &doc, "Bloc de notas", 100).unwrap();
        assert_eq!(leer(&raiz).len(), 1);
        // Nada cambio.
        assert!(revisar(&raiz, 200).is_empty());
        // Guardado con lo mismo (otra hora, mismo contenido): nada.
        let mut a = leer(&raiz);
        a[0].modificado -= 5_000;
        escribir(&raiz, &a).unwrap();
        assert!(revisar(&raiz, 300).is_empty());
        // Y ya no se vuelve a leer: queda apuntada la hora de verdad.
        assert_eq!(leer(&raiz)[0].modificado, estado(&doc).unwrap().0);
        // Guardado con otra cosa: vuelve con la marca y su peso.
        std::fs::write(&doc, "hola, mundo").unwrap();
        let v = revisar(&raiz, 400);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].ficha, "p1");
        assert_eq!(v[0].mensaje.bytes, 11);
        assert_eq!(
            de(&v[0].mensaje).map(|e| (e.app, e.fecha, e.veces)),
            Some(("Bloc de notas".into(), 400, 1))
        );
        let leido = crate::cuaderno::Cuaderno::leer_de(&carpeta).unwrap();
        assert_eq!(leido.mensajes.len(), 1);
        assert_eq!(de(&leido.mensajes[0]).map(|e| e.veces), Some(1));
        // Lo apuntado ya es lo nuevo: sin otro cambio, nada.
        assert!(revisar(&raiz, 500).is_empty());
        // Otra vez: dos.
        std::fs::write(&doc, "hola, mundo otra vez").unwrap();
        let v = revisar(&raiz, 600);
        assert_eq!(
            v.first().and_then(|v| de(&v.mensaje)).map(|e| e.veces),
            Some(2)
        );
        // Caso negativo: el mensaje borrado se deja de mirar.
        let ids = std::collections::BTreeSet::from(["m1".to_string()]);
        crate::cuaderno::quitar(&carpeta, &ids).unwrap();
        std::fs::write(&doc, "ya no").unwrap();
        assert!(revisar(&raiz, 700).is_empty());
        assert!(leer(&raiz).is_empty());
        // Y lo que no se toca en un dia, tambien.
        abierto(&raiz, "p1", "m1", &doc, "Bloc de notas", 1_000).unwrap();
        assert!(revisar(&raiz, 1_000 + VIGENCIA_MS + 1).is_empty());
        assert!(leer(&raiz).is_empty());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
