//! **«Enviar a PixAgent»** (Windows `pixagent.rs`, docs/integraciones.md):
//! lo que se le pide desde PinDesk (un mensaje del chat con sus adjuntos) va
//! al PixAgent abierto en este equipo, y lo que hace vuelve **al chat** como
//! adjuntos de un mensaje y, si lo pidio, **fijado en pantalla**.
//!
//! El protocolo es el suyo (`pindesk_pixagent`: su HTTP y su WebSocket).
//! Aqui, lo que no es ventana: leer los adjuntos con su tope, subirlos, la
//! tarea con quien decide (la persona, desde Swift: **cada permiso lo ve
//! ella y «No» por defecto**, nada se aprueba solo) y bajar lo creado a
//! `<datos>/cache/pixagent/<sesion>/`. Las cajas, los avisos y meterlo en
//! el chat, en Swift (`Chat/EnviarAPixAgent.swift`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pindesk_pixagent::cliente::{Cliente, Oyente};
use pindesk_pixagent::config::{self, Permisos};
use pindesk_pixagent::protocolo::{self, Permiso, Pregunta};

use crate::{ErrorNucleo, Nucleo};

/// El tope de un adjunto (PixAgent reduce las fotos; un PDF enorme no tiene
/// sentido mandarlo por aqui).
const TOPE_ADJUNTO: u64 = 200 * 1024 * 1024;

/// Como esta PixAgent en este equipo.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EstadoPixagent {
    /// Contesta en su puerto.
    pub abierto: bool,
    /// Esta en el disco (aunque no conteste).
    pub instalado: bool,
    pub version: String,
    /// Su modo de permisos: `auto`, `ask`, `full` u otro.
    pub permisos: String,
    pub puerto: u16,
    /// Contesto, pero no como PixAgent (un 401, otro programa en el puerto).
    pub no_se_entiende: Option<String>,
    /// Su pagina, para instalarlo o abrirlo.
    pub pagina: String,
}

/// Una imagen ya en PNG (una captura) para mandarle.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AdjuntoPixagent {
    pub nombre: String,
    pub datos: Vec<u8>,
}

/// Lo que dejo una tarea, ya en este Mac.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ResultadoPixagent {
    /// Su ultimo texto.
    pub texto: String,
    /// Lo creado y bajado: las imagenes y lo demas (rutas de este Mac).
    pub imagenes: Vec<String>,
    pub archivos: Vec<String>,
    /// Lo que pidio fijar en pantalla (su herramienta `pixpin`).
    pub a_fijar: Vec<String>,
    /// Lo que salio mal por el camino.
    pub fallos: Vec<String>,
    /// Lo que no se pudo traer (rutas de su workspace).
    pub no_bajados: Vec<String>,
    pub cancelada: bool,
}

/// **Quien decide** lo que el agente pide: la persona, en Swift. Se llama
/// desde el hilo de la tarea (nunca el principal).
#[uniffi::export(callback_interface)]
pub trait PersonaPixagent: Send + Sync {
    /// Pide permiso para `herramienta` con lo que haria (`resumen`).
    /// `true` deja.
    fn permiso(&self, herramienta: String, resumen: String, modo: String) -> bool;
    /// Pregunta algo: la caja empieza con `partida` (la pregunta y sus
    /// opciones); `None`, sin respuesta.
    fn pregunta(&self, partida: String) -> Option<String>;
    /// Si quiere pararla (se mira entre evento y evento).
    fn cancelar(&self) -> bool;
}

struct Oido<'a> {
    persona: &'a dyn PersonaPixagent,
    modo: String,
}

impl Oyente for Oido<'_> {
    fn permiso(&mut self, p: &Permiso) -> bool {
        let resumen: String = p.resumen.chars().take(1500).collect();
        self.persona.permiso(p.herramienta.clone(), resumen, self.modo.clone())
    }

    fn pregunta(&mut self, q: &Pregunta) -> Option<String> {
        let partida = protocolo::caja_de_pregunta(q);
        let escrito = self.persona.pregunta(partida.clone())?;
        protocolo::respuesta_de_la_caja(q, &partida, &escrito)
    }

    fn cancelar(&mut self) -> bool {
        self.persona.cancelar()
    }
}

fn en_el_disco() -> config::EnElDisco {
    config::en_el_disco(&|k| std::env::var(k).ok())
}

fn texto_de_permisos(p: &Permisos) -> String {
    p.texto().to_string()
}

/// **Mira si PixAgent esta** (una peticion corta a su puerto).
#[uniffi::export]
pub fn pixagent_estado() -> EstadoPixagent {
    let d = en_el_disco();
    let mut e = EstadoPixagent {
        abierto: false,
        instalado: d.instalado,
        version: String::new(),
        permisos: String::new(),
        puerto: d.config.puerto,
        no_se_entiende: None,
        pagina: pindesk_pixagent::README.into(),
    };
    match Cliente::de_config(&d.config).estado() {
        Ok(s) => {
            e.abierto = true;
            e.version = s.version;
            e.permisos = texto_de_permisos(&s.permisos);
        }
        Err(pindesk_pixagent::http::Fallo::Respuesta(m)) => e.no_se_entiende = Some(m),
        Err(_) => {}
    }
    e
}

fn nombre_de(ruta: &Path) -> String {
    ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "archivo".into())
}

fn leer_adjuntos(ficheros: &[String], pngs: Vec<AdjuntoPixagent>) -> Result<Vec<(String, Vec<u8>)>, ErrorNucleo> {
    let mut v: Vec<(String, Vec<u8>)> = pngs.into_iter().map(|p| (p.nombre, p.datos)).collect();
    for f in ficheros {
        let ruta = Path::new(f);
        let nombre = nombre_de(ruta);
        if std::fs::metadata(ruta).is_ok_and(|m| m.len() > TOPE_ADJUNTO) {
            return Err(ErrorNucleo::Argumento { detalle: format!("grande:{nombre}") });
        }
        let datos = std::fs::read(ruta).map_err(|e| ErrorNucleo::Disco { detalle: format!("{nombre}: {e}") })?;
        v.push((nombre, datos));
    }
    Ok(v)
}

fn es_imagen(p: &Path) -> bool {
    p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
        matches!(x.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "heic")
    })
}

/// Un nombre que aun no esta en `carpeta`.
fn libre(carpeta: &Path, nombre: &str) -> PathBuf {
    let p = carpeta.join(nombre);
    if !p.exists() {
        return p;
    }
    let base = Path::new(nombre);
    let raiz = base.file_stem().and_then(|s| s.to_str()).unwrap_or("resultado");
    let ext = base.extension().and_then(|s| s.to_str());
    (2..1000)
        .map(|i| match ext {
            Some(x) => carpeta.join(format!("{raiz} ({i}).{x}")),
            None => carpeta.join(format!("{raiz} ({i})")),
        })
        .find(|p| !p.exists())
        .unwrap_or(p)
}

fn carpeta_de_sesion(raiz: &Path, sesion: &str) -> PathBuf {
    let s: String = sesion
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    raiz.join("cache").join("pixagent").join(if s.is_empty() { "sin-sesion".into() } else { s })
}

#[uniffi::export]
impl Nucleo {
    /// **Hace la tarea** `tarea` en PixAgent con los `ficheros` del disco y
    /// las `pngs` (capturas): los sube, la hace preguntando a `persona` y
    /// baja lo creado. Tarda (minutos): llamarla fuera del hilo principal.
    /// Un adjunto de mas de 200 MB es `Argumento` con `grande:<nombre>`.
    pub fn pixagent_tarea(
        &self,
        tarea: String,
        ficheros: Vec<String>,
        pngs: Vec<AdjuntoPixagent>,
        persona: Box<dyn PersonaPixagent>,
    ) -> Result<ResultadoPixagent, ErrorNucleo> {
        let falla = |f: pindesk_pixagent::http::Fallo| ErrorNucleo::Asistente { detalle: f.to_string() };
        let d = en_el_disco();
        let c = Cliente::de_config(&d.config);
        let estado = c.estado().map_err(falla)?;
        let datos = leer_adjuntos(&ficheros, pngs)?;
        let subidos = c.subir(&datos).map_err(falla)?;
        let mut oido = Oido { persona: persona.as_ref(), modo: texto_de_permisos(&estado.permisos) };
        let r = c.tarea(&tarea, &subidos, &mut oido).map_err(falla)?;
        let carpeta = carpeta_de_sesion(self.ruta(), &r.sesion);
        std::fs::create_dir_all(&carpeta)?;
        let mut locales: BTreeMap<String, PathBuf> = BTreeMap::new();
        let mut no_bajados = Vec::new();
        for rel in &r.archivos {
            let destino = libre(&carpeta, &protocolo::nombre_local(rel));
            match c.bajar(rel).ok().and_then(|b| std::fs::write(&destino, b).ok()) {
                Some(()) => {
                    locales.insert(rel.clone(), destino);
                }
                None => no_bajados.push(rel.clone()),
            }
        }
        let (imagenes, archivos): (Vec<&PathBuf>, Vec<&PathBuf>) =
            r.archivos.iter().filter_map(|a| locales.get(a)).partition(|p| es_imagen(p));
        let texto_de = |v: Vec<&PathBuf>| v.into_iter().map(|p| p.display().to_string()).collect();
        Ok(ResultadoPixagent {
            texto: r.texto.chars().take(20_000).collect(),
            imagenes: texto_de(imagenes),
            archivos: texto_de(archivos),
            a_fijar: r.a_fijar.iter().filter_map(|a| locales.get(a)).map(|p| p.display().to_string()).collect(),
            fallos: r.fallos.iter().take(5).map(|f| f.chars().take(500).collect()).collect(),
            no_bajados,
            cancelada: r.cancelada,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_nombres_que_no_pisan_y_la_carpeta_de_la_sesion() {
        let d = std::env::temp_dir().join(format!("pixpin-pixagent-libre-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(libre(&d, "plano.png"), d.join("plano.png"));
        std::fs::write(d.join("plano.png"), b"x").unwrap();
        assert_eq!(libre(&d, "plano.png"), d.join("plano (2).png"));
        assert!(es_imagen(Path::new("a.JPG")) && !es_imagen(Path::new("a.pdf")));
        assert_eq!(carpeta_de_sesion(&d, "s/../1"), d.join("cache/pixagent/s____1"));
        assert_eq!(carpeta_de_sesion(&d, ""), d.join("cache/pixagent/sin-sesion"));
        // Caso negativo: un adjunto que no esta no se manda a medias.
        assert!(leer_adjuntos(&[d.join("no-esta.pdf").display().to_string()], Vec::new()).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
