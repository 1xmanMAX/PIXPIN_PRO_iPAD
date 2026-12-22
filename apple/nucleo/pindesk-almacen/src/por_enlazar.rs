//! **Lo que se esta enlazando a una base, apuntado en el disco** mientras se
//! copia (`sincro/por-enlazar/<id>.json`, uno por pedido). Copiar un archivo
//! del equipo al chat de una base puede tardar minutos; si entre tanto se
//! cierra la ventana o la app, el archivo quedaba guardado sin fila que lo
//! ensenara y sin decirlo. Apuntado, se acaba al volver a abrir.
//!
//! Se apunta antes de empezar, cada archivo copiado se cambia por su mensaje
//! ([`copiar`]) y se borra ([`quitar`]) con la fila ya hecha.

use std::path::{Path, PathBuf};

use pindesk_bases::formato::codificacion;
use pindesk_bases::interfaz::enlaces::AEnlazar;
use pindesk_bases::modelo::*;
use pindesk_proyecto::cuaderno::Mensaje;
use pindesk_proyecto::referencia_de_archivo as referencia;
use serde::{Deserialize, Serialize};

/// Hasta cuanto pesa un archivo del que se calcula la huella al enlazarlo
/// (el enlace la espera): 512 MB.
pub const MAX_SHA: i64 = 512 << 20;

/// Las veces que se retoma uno que no se deja acabar (se cae la app cada
/// vez, la base no aparece).
pub const MAX_INTENTOS: u32 = 3;

/// La fila que se hace con un mensaje del chat, y su plantilla.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilaDeMensaje {
    pub texto: String,
    pub nombre: String,
    /// Como se ensena el archivo en la fila.
    pub modo: Option<ModoMedio>,
    pub plantilla: Option<String>,
}

/// Lo que se va a enlazar a una base: a esa fila, o una nueva por cada cosa.
#[derive(Clone, Debug, PartialEq)]
pub struct PorEnlazar {
    pub id: String,
    pub base: IdBase,
    pub fila: Option<(IdFila, Option<IdProp>)>,
    /// Lo que ya es un mensaje (o un enlace).
    pub elementos: Vec<AEnlazar>,
    /// Los que faltan por copiar al chat de la base, con su nombre.
    pub ficheros: Vec<(PathBuf, String)>,
    /// Los que no se pudieron copiar: su nombre.
    pub fallidos: Vec<String>,
    /// Una carpeta temporal que se tira al acabar de copiar.
    pub tirar: Option<PathBuf>,
    /// No es un enlace: la fila que se hace con un mensaje de otro chat.
    pub mensaje: Option<FilaDeMensaje>,
    pub intentos: u32,
}

impl PorEnlazar {
    pub fn nuevo(base: IdBase) -> PorEnlazar {
        PorEnlazar {
            id: pindesk_proyecto::codigos::nuevo(),
            base,
            fila: None,
            elementos: Vec::new(),
            ficheros: Vec::new(),
            fallidos: Vec::new(),
            tirar: None,
            mensaje: None,
            intentos: 0,
        }
    }

    /// Si hay que leer algo entero: copiar un archivo, sacar una huella.
    pub fn tarda(&self) -> bool {
        !self.ficheros.is_empty()
            || self
                .elementos
                .iter()
                .any(|x| referencia::sin_huella(&x.archivo))
    }
}

#[derive(Serialize, Deserialize)]
struct EnDisco {
    base: String,
    #[serde(default)]
    fila: Option<String>,
    #[serde(default)]
    prop: Option<String>,
    /// Cada uno, su nombre y su referencia como en una fila.
    #[serde(default)]
    elementos: Vec<(String, String)>,
    #[serde(default)]
    ficheros: Vec<(PathBuf, String)>,
    #[serde(default)]
    fallidos: Vec<String>,
    #[serde(default)]
    tirar: Option<PathBuf>,
    #[serde(default)]
    mensaje: Option<MensajeEnDisco>,
    #[serde(default)]
    intentos: u32,
}

#[derive(Serialize, Deserialize)]
struct MensajeEnDisco {
    texto: String,
    nombre: String,
    modo: Option<String>,
    plantilla: Option<String>,
}

fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("sincro").join("por-enlazar")
}

fn fichero(raiz: &Path, id: &str) -> PathBuf {
    carpeta(raiz).join(format!("{id}.json"))
}

/// Apunta `p`, o lo pone al dia.
pub fn poner(raiz: &Path, p: &PorEnlazar) -> std::io::Result<()> {
    let e = EnDisco {
        base: p.base.as_str().to_string(),
        fila: p.fila.as_ref().map(|f| f.0.as_str().to_string()),
        prop: p
            .fila
            .as_ref()
            .and_then(|f| f.1.as_ref())
            .map(|x| x.as_str().to_string()),
        elementos: p
            .elementos
            .iter()
            .map(|x| {
                let r = codificacion::ref_archivo(&x.archivo);
                (x.nombre.clone(), pindesk_bases::json::escribir_objeto(&r))
            })
            .collect(),
        ficheros: p.ficheros.clone(),
        fallidos: p.fallidos.clone(),
        tirar: p.tirar.clone(),
        mensaje: p.mensaje.as_ref().map(|m| MensajeEnDisco {
            texto: m.texto.clone(),
            nombre: m.nombre.clone(),
            modo: m.modo.map(|x| x.nombre().to_string()),
            plantilla: m.plantilla.clone(),
        }),
        intentos: p.intentos,
    };
    let t = serde_json::to_vec(&e).map_err(std::io::Error::other)?;
    pindesk_sincro::disco::escribir_atomico(&fichero(raiz, &p.id), &t)
}

/// `p` ya esta en su base (o se dejo por imposible).
pub fn quitar(raiz: &Path, id: &str) {
    let _ = std::fs::remove_file(fichero(raiz, id));
}

fn leer_uno(f: &Path) -> Option<PorEnlazar> {
    let id = f.file_name()?.to_str()?.strip_suffix(".json")?.to_string();
    let e: EnDisco = serde_json::from_slice(&std::fs::read(f).ok()?).ok()?;
    Some(PorEnlazar {
        id,
        base: IdBase::new(e.base),
        fila: e.fila.map(|x| (IdFila::new(x), e.prop.map(IdProp::new))),
        elementos: e
            .elementos
            .into_iter()
            .filter_map(|(nombre, r)| {
                let o = pindesk_bases::json::objeto(&r)?;
                let archivo = codificacion::ref_archivo_de(&o).ok()?;
                Some(AEnlazar { archivo, nombre })
            })
            .collect(),
        ficheros: e.ficheros,
        fallidos: e.fallidos,
        tirar: e.tirar,
        mensaje: e.mensaje.map(|m| FilaDeMensaje {
            texto: m.texto,
            nombre: m.nombre,
            modo: m.modo.as_deref().and_then(ModoMedio::de_nombre),
            plantilla: m.plantilla,
        }),
        intentos: e.intentos,
    })
}

/// Lo que quedo sin acabar, por su id.
pub fn pendientes(raiz: &Path) -> Vec<PorEnlazar> {
    let Ok(l) = std::fs::read_dir(carpeta(raiz)) else {
        return Vec::new();
    };
    let mut v: Vec<PorEnlazar> = l.flatten().filter_map(|e| leer_uno(&e.path())).collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// **La parte que tarda**: las huellas que falten y los ficheros, uno a uno,
/// al chat de la base. `guardar` copia uno y devuelve su mensaje. Lo hecho
/// queda apuntado al momento: si se corta, se sigue por el siguiente.
///
/// **Solo mientras la base viva**, mirado antes de cada uno: guardar en una
/// borrada rehace su carpeta, y con ella puesta la papelera ya no puede
/// devolverla. `false`: no esta (o no se sabe) y lo que falta sigue apuntado.
pub fn copiar(
    raiz: &Path,
    p: &mut PorEnlazar,
    guardar: &dyn Fn(&str, &Path) -> Option<Mensaje>,
) -> bool {
    let chat = crate::colecciones::chat_de(p.base.as_str());
    let vive = || {
        pindesk_proyecto::vista::DiscoPc::nuevo(raiz)
            .leer_ficha_de(&chat)
            .is_ok_and(|f| f.is_some())
    };
    if !vive() {
        return false;
    }
    for x in &mut p.elementos {
        x.archivo = referencia::con_huella(raiz, &x.archivo, MAX_SHA);
    }
    while let Some((origen, nombre)) = p.ficheros.first().cloned() {
        if !vive() {
            return false;
        }
        let m = Some(&origen)
            .filter(|f| f.is_file())
            .and_then(|f| guardar(&nombre, f));
        match m {
            Some(m) => p.elementos.push(AEnlazar {
                archivo: referencia::de_hasta(raiz, &chat, &m, None, MAX_SHA),
                nombre,
            }),
            None => p.fallidos.push(nombre),
        }
        p.ficheros.remove(0);
        // Si no se deja apuntar, se enlaza igual al acabar.
        let _ = poner(raiz, p);
    }
    if let Some(t) = p.tirar.take() {
        let _ = std::fs::remove_dir_all(t);
        let _ = poner(raiz, p);
    }
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_proyecto::almacen::{self, Ficha};
    use pindesk_proyecto::cuaderno::{Clase, Sello};

    fn raiz(n: &str) -> PathBuf {
        let r = std::env::temp_dir().join(format!("pindesk-porenlazar-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let base = Ficha {
            id: "colB1".into(),
            ..Ficha::nueva("Obras", 5, "PC01")
        };
        almacen::Indice::anadir(&r, base).unwrap();
        r
    }

    /// Se borra la base antes o a media copia: ni se rehace su carpeta ni se
    /// pierde lo que faltaba, y la papelera la puede devolver.
    #[test]
    fn a_una_base_borrada_no_se_le_copia_nada() {
        let r = raiz("borrada");
        let mut p = pedido(&r);
        let copiados = std::cell::Cell::new(0);
        assert!(!copiar(&r, &mut p, &|n, f| {
            copiados.set(copiados.get() + 1);
            let m = guarda(&r, n, f);
            almacen::borrar_proyectos(&r, &["colB1".to_string()], 9).unwrap();
            m
        }));
        assert_eq!(copiados.get(), 1);
        assert!(!copiar(&r, &mut p, &|_, _| unreachable!()));
        assert!(!r.join("proyectos/colB1").exists());
        assert_eq!(p.ficheros.len(), 2);
        assert_eq!(pendientes(&r), [p]);
        assert!(r.join("temporal/c.pdf").is_file());
        assert_eq!(almacen::en_papelera(&r).len(), 1);
        std::fs::remove_dir_all(r).unwrap();
    }

    fn guarda(raiz: &Path, nombre: &str, f: &Path) -> Option<Mensaje> {
        let (ruta, bytes) =
            pindesk_proyecto::almacen::copiar_adjunto(raiz, "colB1", nombre, f).ok()?;
        let sello = Sello {
            cuando: 5,
            numero: 1,
            aparato: "PC01".into(),
            proyecto: "colB1".into(),
        };
        let mut m = Mensaje::adjunto(Clase::Archivo, nombre, &ruta, bytes, &sello);
        m.uid = Some(format!("UID-{nombre}"));
        Some(m)
    }

    /// Un pedido de tres ficheros: el segundo no esta.
    fn pedido(r: &Path) -> PorEnlazar {
        let tmp = r.join("temporal");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("a.pdf"), "uno").unwrap();
        std::fs::write(tmp.join("c.pdf"), "tres").unwrap();
        PorEnlazar {
            fila: Some((IdFila::new("F1"), Some(IdProp::new("arch")))),
            elementos: vec![AEnlazar {
                archivo: RefArchivo::Enlace("https://azulejos.es".into()),
                nombre: "azulejos".into(),
            }],
            ficheros: ["a.pdf", "b.pdf", "c.pdf"]
                .map(|n| (tmp.join(n), n.to_string()))
                .into(),
            tirar: Some(tmp),
            ..PorEnlazar::nuevo(IdBase::new("B1"))
        }
    }

    #[test]
    fn va_y_vuelve_del_disco() {
        let r = raiz("ida");
        assert!(pendientes(&r).is_empty());
        let mut p = pedido(&r);
        p.mensaje = Some(FilaDeMensaje {
            texto: "hola".into(),
            nombre: "Nota".into(),
            modo: Some(ModoMedio::Plano),
            plantilla: Some("P1".into()),
        });
        p.fallidos = vec!["z.pdf".into()];
        p.intentos = 2;
        poner(&r, &p).unwrap();
        assert_eq!(pendientes(&r), [p.clone()]);
        quitar(&r, &p.id);
        assert!(pendientes(&r).is_empty());
        std::fs::remove_dir_all(r).unwrap();
    }

    /// Se cierra con el primero copiado: al volver se sigue por el segundo,
    /// sin copiar dos veces, y lo que falta se dice.
    #[test]
    fn cortado_a_medias_se_acaba_al_abrir_y_dice_lo_que_falta() {
        let r = raiz("cortado");
        let mut p = pedido(&r);
        poner(&r, &p).unwrap();
        let cortado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            copiar(&r, &mut p, &|n, f| {
                assert_ne!(n, "c.pdf", "se cierra la app");
                guarda(&r, n, f)
            })
        }));
        assert!(cortado.is_err());
        let mut otra = pendientes(&r).remove(0);
        assert_eq!(otra.ficheros.len(), 1);
        assert!(copiar(&r, &mut otra, &|n, f| guarda(&r, n, f)));
        assert_eq!(otra.fallidos, ["b.pdf"]);
        let nombres: Vec<&str> = otra.elementos.iter().map(|x| x.nombre.as_str()).collect();
        assert_eq!(nombres, ["azulejos", "a.pdf", "c.pdf"]);
        assert!(otra.elementos[1..].iter().all(|x| {
            x.archivo
                .datos()
                .is_some_and(|d| d.sha.is_some() && d.ruta.is_some())
        }));
        assert!(!r.join("temporal").exists());
        // Copiado y sin enlazar todavia: sigue apuntado hasta que haya fila.
        assert_eq!(pendientes(&r), [otra.clone()]);
        assert!(!otra.tarda());
        let archivos = r.join("proyectos/colB1/archivos");
        assert_eq!(std::fs::read_dir(archivos).unwrap().count(), 2);
        std::fs::remove_dir_all(r).unwrap();
    }
}
