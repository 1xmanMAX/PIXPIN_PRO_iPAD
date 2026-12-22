//! **El chat «Ejemplos»** (Android `39b7c616` y `5ccc8c2d`, 6-dic-2026,
//! `inicio/Ejemplos.kt`): al entrar por primera vez en este PC, un chat
//! aparte de «Mensajes guardados» con un ejemplo de cada cosa que PinDesk
//! abre, que se abre de entrada.
//!
//! Los ficheros son los de Android (`assets/ejemplos/`, hechos por su
//! `herramientas/ejemplos/generar.py`; aqui en `apps/pindesk/recursos/
//! ejemplos/`): PDF, Word, Excel, PowerPoint, Markdown, el plano de una
//! casita en DXF, la misma casita en IFC, su cronograma de Primavera P6, una
//! melodia, un video y un lienzo ya dibujado. Escritos aqui, en el idioma de
//! la app: el saludo, una lista de tareas y una nota. Los documentos van en
//! espanol si la app esta en espanol y en ingles si no.
//!
//! **No se duplican**: el chat y cada mensaje tienen su id fijo, el mismo
//! aparato ([`aparato`]) y la misma hora ([`HORA`]) que en Android, asi que
//! los codigos de la sincronizacion coinciden: si llegan desde el movil, son
//! los mismos. Se crean una vez por PC (la marca [`MARCA`] en la raiz); si
//! el usuario borra el chat, no vuelve.
//!
//! Lo que Android pone y aqui no: la figura de fabrica (un lienzo con los
//! ejes xyz que hace el motor del movil). Su sitio en el orden se guarda,
//! para que los demas tengan la misma hora que en Android.

use std::path::Path;

use crate::almacen::{self, Ficha, Indice};
use crate::cuaderno::{self, Clase, Mensaje};
use crate::mini;

/// El id del chat.
pub const CHAT: &str = "pr-ejemplos";
/// La hora de los ejemplos: 6-dic-2026, 12:00 UTC (fija, como en Android).
pub const HORA: i64 = 1_796_558_400_000;
/// La marca de «ya se crearon en este PC», en la raiz de los datos.
pub const MARCA: &str = "ejemplos-creados";
/// El dibujo del lienzo de ejemplo.
pub const DIBUJO_LIENZO: &str = "dib-ejemplos-lienzo";

/// El «aparato donde nacio» de los ejemplos: el mismo en todos los aparatos
/// (`Codigos.de("aparato:ejemplos").take(4)` de Android).
pub fn aparato() -> String {
    crate::codigos::de("aparato:ejemplos")
        .chars()
        .take(4)
        .collect()
}

/// El id del mensaje de `clave`.
pub fn id_de(clave: &str) -> String {
    format!("ejemplo-{clave}")
}

/// La carpeta de los documentos segun el idioma de la app (`es`, `pt-BR`…):
/// `es` en espanol y `en` en los demas.
pub fn idioma_de_los_archivos(etiqueta: &str) -> &'static str {
    let l = etiqueta.split(['-', '_']).next().unwrap_or_default();
    if l.eq_ignore_ascii_case("es") {
        "es"
    } else {
        "en"
    }
}

/// Un fichero de los ejemplos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Archivo {
    /// Da el id del mensaje.
    pub clave: &'static str,
    /// La clave del titulo en el catalogo de idiomas.
    pub titulo: &'static str,
    pub nombre: &'static str,
    /// Si no depende del idioma (`comunes/`).
    pub comun: bool,
}

impl Archivo {
    /// Su ruta dentro de `ejemplos/`.
    pub fn ruta(&self, idioma: &str) -> String {
        let carpeta = if self.comun { "comunes" } else { idioma };
        format!("{carpeta}/{}", self.nombre)
    }
}

const fn archivo(clave: &'static str, titulo: &'static str, nombre: &'static str) -> Archivo {
    Archivo {
        clave,
        titulo,
        nombre,
        comun: false,
    }
}

/// Los ficheros, en el orden del chat (el de Android).
pub const ARCHIVOS: [Archivo; 10] = [
    archivo("pdf", "ejemplos-pdf", "guia-rapida.pdf"),
    archivo("word", "ejemplos-word", "carta.docx"),
    archivo("excel", "ejemplos-excel", "presupuesto.xlsx"),
    archivo("powerpoint", "ejemplos-ppt", "presentacion.pptx"),
    archivo("markdown", "ejemplos-md", "apuntes.md"),
    archivo("plano", "ejemplos-plano", "casita.dxf"),
    archivo("modelo3d", "ejemplos-3d", "casita.ifc"),
    archivo("cronograma", "ejemplos-cronograma", "cronograma.xer"),
    Archivo {
        clave: "audio",
        titulo: "ejemplos-audio",
        nombre: "melodia.m4a",
        comun: true,
    },
    Archivo {
        clave: "video",
        titulo: "ejemplos-video",
        nombre: "pindesk-promo.mp4",
        comun: true,
    },
];

/// El lienzo ya dibujado (`<idioma>/lienzo.excalidraw`).
pub const LIENZO: &str = "lienzo.excalidraw";

/// Si ya se crearon en este PC.
pub fn ya_creados(raiz: &Path) -> bool {
    raiz.join(MARCA).exists()
}

/// **Al entrar**: si toca crear y abrir el chat (`PrimerArranque.
/// abrirEjemplosAlEntrar` de Android). Solo al pasar de nadie dentro
/// (`antes`) a alguien dentro (`ahora`), y la primera vez en este PC.
pub fn abrir_al_entrar(antes: bool, ahora: bool, ya_creados: bool) -> bool {
    !antes && ahora && !ya_creados
}

/// **El primer arranque sin entrar** (Android 0.278,
/// `PrimerArranque.abrirEjemplosAlArrancar`): si al arrancar toca crear y
/// abrir el chat. Sin entrada obligatoria (o con alguien ya dentro), la
/// primera vez en este PC y solo recien instalada (quien ya usaba PinDesk y
/// se actualiza no se encuentra un chat nuevo).
pub fn abrir_al_arrancar(
    obligatoria: bool,
    dentro: bool,
    ya_creados: bool,
    recien_instalada: bool,
) -> bool {
    !(obligatoria && !dentro) && !ya_creados && recien_instalada
}

/// **Crea el chat y sus ejemplos** (trabajo de disco: fuera del hilo de la
/// pantalla). `t` da los textos del catalogo de idiomas; `leer`, los bytes
/// de un fichero de `ejemplos/` por su ruta (`es/carta.docx`); `ahora`, ms
/// UTC. Devuelve el id del chat si existe al acabar, o `None` (el usuario lo
/// borro despues de crearlo). Una segunda llamada no anade nada.
pub fn crear(
    raiz: &Path,
    etiqueta_idioma: &str,
    t: &dyn Fn(&str) -> String,
    leer: &dyn Fn(&str) -> Option<Vec<u8>>,
    ahora: i64,
) -> std::io::Result<Option<String>> {
    // Uno a la vez (el arranque y volver a entrar).
    static UNO: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = UNO.lock().unwrap_or_else(|e| e.into_inner());
    if ya_creados(raiz) {
        let indice = Indice::leer_si_esta(raiz)?;
        return Ok(indice.buscar(CHAT).map(|f| f.id.clone()));
    }
    let aparato = aparato();
    Indice::cambiar(raiz, |indice| {
        if indice.buscar(CHAT).is_none() {
            indice.proyectos.push(Ficha {
                id: CHAT.to_string(),
                nombre: t("ejemplos-chat"),
                uid: None,
                creado: HORA,
                aparato: Some(aparato.clone()),
                tocado: ahora,
                ..Default::default()
            });
        }
        Ok(())
    })?;
    let carpeta = almacen::carpeta(raiz, CHAT);
    std::fs::create_dir_all(&carpeta)?;
    let ya: Vec<String> = match cuaderno::Cuaderno::leer_de(&carpeta) {
        Ok(c) => c.mensajes.into_iter().map(|m| m.id).collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let idioma = idioma_de_los_archivos(etiqueta_idioma);
    let mut orden = 0i64;
    let mut poner = |clave: &str, m: &mut dyn FnMut(&str, i64, i64) -> Option<Mensaje>| {
        orden += 1;
        let id = id_de(clave);
        if ya.contains(&id) {
            return Ok(());
        }
        let Some(mut m) = m(&id, HORA + orden * 1_000, orden) else {
            return Ok(());
        };
        m.proyecto = Some(CHAT.to_string());
        m.aparato = Some(aparato.clone());
        // El codigo unico sale del id, como en Android: el mismo en todos.
        m.uid = None;
        cuaderno::anadir(&carpeta, &m)
    };
    let base = |id: &str, cuando: i64, numero: i64, clase: Clase| Mensaje {
        id: id.to_string(),
        cuando,
        clase: Some(clase),
        numero,
        ..Default::default()
    };
    poner("bienvenida", &mut |id, cuando, n| {
        Some(Mensaje {
            texto: t("ejemplos-bienvenida"),
            ..base(id, cuando, n, Clase::Nota)
        })
    })?;
    for a in ARCHIVOS {
        poner(a.clave, &mut |id, cuando, n| {
            let bytes = leer(&a.ruta(idioma))?;
            let extension = a.nombre.rsplit_once('.').map_or("", |(_, e)| e);
            let nombre = format!("{}.{extension}", t(a.titulo));
            let ruta = almacen::guardar_adjunto(raiz, CHAT, &nombre, &bytes).ok()?;
            let clase = if extension == "m4a" {
                Clase::Voz
            } else {
                Clase::Archivo
            };
            Some(Mensaje {
                ruta: Some(ruta),
                nombre,
                bytes: bytes.len() as i64,
                ..base(id, cuando, n, clase)
            })
        })?;
    }
    poner("lienzo", &mut |id, cuando, n| {
        let bytes = leer(&format!("{idioma}/{LIENZO}"))?;
        let ruta = almacen::lienzo(raiz, CHAT, DIBUJO_LIENZO);
        std::fs::create_dir_all(ruta.parent()?).ok()?;
        std::fs::write(&ruta, &bytes).ok()?;
        Some(Mensaje {
            nombre: t("ejemplos-lienzo"),
            referencia: Some(DIBUJO_LIENZO.to_string()),
            ..base(id, cuando, n, Clase::Dibujo)
        })
    })?;
    // La figura de fabrica de Android: aqui no (ver el modulo), pero ocupa
    // su sitio en el orden.
    poner("figura", &mut |_, _, _| None)?;
    poner("tareas", &mut |id, cuando, n| {
        let tarea = |clave: &str, hecha: bool| mini::Tarea {
            texto: t(clave),
            hecha,
            nivel: 0,
            marca: None,
        };
        let titulo = t("ejemplos-tareas");
        let documento = mini::escribir_tareas(
            &titulo,
            &[
                tarea("ejemplos-tarea-1", true),
                tarea("ejemplos-tarea-2", false),
                tarea("ejemplos-tarea-3", false),
            ],
        );
        Some(Mensaje {
            miniapp: Some(mini::TAREAS.to_string()),
            texto: documento,
            ..base(id, cuando, n, Clase::MiniApp)
        })
    })?;
    poner("nota", &mut |id, cuando, n| {
        Some(Mensaje {
            texto: t("ejemplos-nota"),
            ..base(id, cuando, n, Clase::Nota)
        })
    })?;
    std::fs::write(raiz.join(MARCA), b"1")?;
    let indice = Indice::leer_si_esta(raiz)?;
    Ok(indice.buscar(CHAT).map(|f| f.id.clone()))
}

#[cfg(test)]
mod pruebas {
    //! Las de `EjemplosTest` y `PrimerArranqueReglasTest` de Android que
    //! valen en el PC.
    use super::*;

    fn raiz(etiqueta: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pindesk-ejemplos-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn t(k: &str) -> String {
        format!("«{k}»")
    }

    fn leer(ruta: &str) -> Option<Vec<u8>> {
        Some(format!("bytes de {ruta}").into_bytes())
    }

    fn mensajes(r: &Path) -> Vec<Mensaje> {
        cuaderno::Cuaderno::leer_de(&almacen::carpeta(r, CHAT))
            .unwrap()
            .mensajes
    }

    #[test]
    fn crea_el_chat_con_todo_una_sola_vez() {
        let r = raiz("una-vez");
        assert!(!ya_creados(&r));
        assert_eq!(
            crear(&r, "es", &t, &leer, 5).unwrap().as_deref(),
            Some(CHAT)
        );
        assert!(ya_creados(&r));
        let m = mensajes(&r);
        // Saludo, 10 ficheros, lienzo, tareas y nota (la figura no).
        assert_eq!(m.len(), 14);
        assert_eq!(m[0].id, "ejemplo-bienvenida");
        assert_eq!(m[0].texto, "«ejemplos-bienvenida»");
        // Las horas y los numeros, los de Android (la figura deja su hueco).
        assert_eq!(m[0].cuando, HORA + 1_000);
        let tareas = m.iter().find(|x| x.id == "ejemplo-tareas").unwrap();
        assert_eq!(tareas.numero, 14);
        assert_eq!(tareas.cuando, HORA + 14_000);
        assert!(tareas.texto.contains("- [x] «ejemplos-tarea-1»"));
        // Los documentos en espanol, con su titulo traducido.
        let pdf = m.iter().find(|x| x.id == "ejemplo-pdf").unwrap();
        assert_eq!(pdf.nombre, "«ejemplos-pdf».pdf");
        let guardado = almacen::carpeta(&r, CHAT).join(pdf.ruta.as_deref().unwrap());
        assert_eq!(
            std::fs::read(guardado).unwrap(),
            b"bytes de es/guia-rapida.pdf"
        );
        let audio = m.iter().find(|x| x.id == "ejemplo-audio").unwrap();
        assert_eq!(audio.clase, Some(Clase::Voz));
        // Todos del mismo aparato fijo y sin uid propio.
        assert!(
            m.iter()
                .all(|x| x.aparato.as_deref() == Some(aparato().as_str()))
        );
        assert!(m.iter().all(|x| x.uid.is_none()));
        let lienzo = almacen::lienzo(&r, CHAT, DIBUJO_LIENZO);
        assert_eq!(
            std::fs::read(lienzo).unwrap(),
            b"bytes de es/lienzo.excalidraw"
        );
        // Otra vez: nada nuevo.
        crear(&r, "es", &t, &leer, 6).unwrap();
        assert_eq!(mensajes(&r).len(), 14);
        let indice = Indice::leer_si_esta(&r).unwrap();
        let f = indice.buscar(CHAT).unwrap();
        assert_eq!(f.creado, HORA);
        assert_eq!(f.nombre, "«ejemplos-chat»");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn borrado_no_vuelve_y_lo_que_ya_llego_no_se_repite() {
        let r = raiz("borrado");
        crear(&r, "en", &t, &leer, 5).unwrap();
        // Borrado por el usuario: ya no esta y no vuelve.
        let mut i = Indice::leer_si_esta(&r).unwrap();
        i.proyectos.retain(|f| f.id != CHAT);
        i.guardar(&r).unwrap();
        assert_eq!(crear(&r, "en", &t, &leer, 6).unwrap(), None);

        // En otro PC llego ya la nota desde el movil: no se repite.
        let r2 = raiz("ya-llego");
        let carpeta = almacen::carpeta(&r2, CHAT);
        std::fs::create_dir_all(&carpeta).unwrap();
        let nota = Mensaje {
            id: id_de("nota"),
            clase: Some(Clase::Nota),
            ..Default::default()
        };
        cuaderno::anadir(&carpeta, &nota).unwrap();
        crear(&r2, "en", &t, &leer, 5).unwrap();
        let m = mensajes(&r2);
        assert_eq!(m.iter().filter(|x| x.id == id_de("nota")).count(), 1);
        let pdf = m.iter().find(|x| x.id == "ejemplo-pdf").unwrap();
        let guardado = almacen::carpeta(&r2, CHAT).join(pdf.ruta.as_deref().unwrap());
        assert_eq!(
            std::fs::read(guardado).unwrap(),
            b"bytes de en/guia-rapida.pdf"
        );
        let _ = std::fs::remove_dir_all(&r);
        let _ = std::fs::remove_dir_all(&r2);
    }

    #[test]
    fn las_reglas_del_primer_arranque() {
        assert_eq!(idioma_de_los_archivos("es"), "es");
        assert_eq!(idioma_de_los_archivos("es-MX"), "es");
        assert_eq!(idioma_de_los_archivos("pt-BR"), "en");
        assert_eq!(idioma_de_los_archivos("en"), "en");
        assert_eq!(ARCHIVOS[8].ruta("es"), "comunes/melodia.m4a");
        assert_eq!(ARCHIVOS[0].ruta("en"), "en/guia-rapida.pdf");
        // Solo al pasar de nadie a alguien, y la primera vez.
        assert!(abrir_al_entrar(false, true, false));
        assert!(!abrir_al_entrar(true, true, false));
        assert!(!abrir_al_entrar(false, false, false));
        assert!(!abrir_al_entrar(false, true, true));
        // Sin entrar (Android 0.278): recien instalada y la primera vez.
        assert!(abrir_al_arrancar(false, false, false, true));
        assert!(abrir_al_arrancar(true, true, false, true));
        // Con la entrada obligatoria y nadie dentro, al entrar.
        assert!(!abrir_al_arrancar(true, false, false, true));
        // Quien se actualiza, o ya los tiene, no.
        assert!(!abrir_al_arrancar(false, false, false, false));
        assert!(!abrir_al_arrancar(false, false, true, true));
        // El aparato es fijo: cuatro signos, el mismo siempre.
        assert_eq!(aparato().chars().count(), 4);
        assert_eq!(aparato(), aparato());
    }
}
