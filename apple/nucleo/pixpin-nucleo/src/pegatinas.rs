//! **El comentario avanzado en los visores del Mac** (Windows 3-nov-2026,
//! `comentarios.rs`; solo leyendo desde el 11-nov, 1fc94a38): la pegatina
//! de comentario que se pega en un punto de un documento (cuatro tipos: tres
//! de urgencia y uno normal) y que es un minichat. Se guarda donde Windows y
//! Android (`pins/draw/anot-<uid>.comentarios.json` de un adjunto del chat,
//! que viaja; `<doc>.pixpin-comentarios.json` si es suelto), junta lo de
//! otro aparato sin perderlo (`pindesk_comentarios::fusion`) y conserva lo
//! que no entiende. Las cuentas son de `pindesk_comentarios`; aqui, donde.

use std::path::{Path, PathBuf};

use pindesk_comentarios::{Ancla, Pegatinas, Quien, Tipo, fichero, fusion};
use pindesk_proyecto::anotado as an;

use crate::{ErrorNucleo, Nucleo};

/// Una pegatina para pintarla y abrir su minichat.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PegatinaMac {
    pub id: String,
    /// `urgente`, `alta`, `media` o `nota`.
    pub tipo: String,
    pub emoji: String,
    /// `0xRRGGBB`.
    pub color: u32,
    pub pagina: u32,
    /// En puntos de la pagina (y hacia abajo desde arriba a la izquierda).
    pub x: f64,
    pub y: f64,
    pub resuelta: bool,
    pub entradas: Vec<EntradaMac>,
}

/// Una entrada del minichat.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EntradaMac {
    pub autor: String,
    pub texto: String,
    pub cuando: i64,
}

/// Si `doc` es un lienzo (`lienzos/<d>.excalidraw` de un chat, o un dibujo
/// suelto): sus pegatinas van en la escena (Windows `Sitio::del_lienzo`).
fn es_lienzo(doc: &Path) -> bool {
    doc.extension().is_some_and(|e| {
        let e = e.to_string_lossy().to_ascii_lowercase();
        matches!(e.as_str(), "excalidraw" | "pixpin" | "pixpin2d")
    })
}

/// El ancla de un punto: en la escena de un lienzo, o en la pagina.
fn ancla(doc: &Path, pagina: u32, x: f64, y: f64) -> Ancla {
    if es_lienzo(doc) {
        Ancla::escena(x, y)
    } else {
        Ancla::pagina(pagina, x, y)
    }
}

/// El fichero de las pegatinas del documento `doc`.
fn fichero_de(raiz: &Path, doc: &Path) -> PathBuf {
    if es_lienzo(doc) {
        return match an::base_del_lienzo(doc) {
            Some(b) => b.fichero(pindesk_sincro::anotado::COMENTARIOS),
            None => {
                let mut n = doc.as_os_str().to_owned();
                n.push(fichero::TERMINACION_SUELTA);
                PathBuf::from(n)
            }
        };
    }
    let es_pdf = doc
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    let base = if es_pdf {
        let proyecto = pindesk_proyecto::capas_del_pdf::de_este_pdf(raiz, doc).map(|p| p.ficha);
        an::base_del_pdf(raiz, doc, proyecto.as_deref())
    } else {
        an::base_del_documento(raiz, doc)
    };
    match base {
        Some(b) => b.fichero(pindesk_sincro::anotado::COMENTARIOS),
        None => {
            let mut n = doc.as_os_str().to_owned();
            n.push(fichero::TERMINACION_SUELTA);
            PathBuf::from(n)
        }
    }
}

fn leer(f: &Path) -> (String, Pegatinas) {
    let t = std::fs::read_to_string(f).unwrap_or_default();
    let p = fichero::leer(&t).unwrap_or_default();
    (t, p)
}

/// Cambia las pegatinas con `cambio`, juntando lo que llego mientras tanto.
fn cambiar(f: &Path, cambio: impl FnOnce(&mut Pegatinas) -> bool) -> Result<bool, ErrorNucleo> {
    let (antes, mut p) = leer(f);
    if !cambio(&mut p) {
        return Ok(false);
    }
    // Lo que escribio otro aparato entre leer y escribir no se pierde.
    let (ahora, disco) = leer(f);
    let p = if ahora != antes {
        fusion::juntar(&disco, &p)
    } else {
        p
    };
    let t = fichero::escribir(&ahora, &p).map_err(|detalle| ErrorNucleo::Disco { detalle })?;
    if let Some(c) = f.parent() {
        std::fs::create_dir_all(c)?;
    }
    an::escribir(f, &t)?;
    Ok(true)
}

/// Lleva las pegatinas de `de` a `a`, cuya hoja `n` es la `orden[n]` de
/// antes. Las de las hojas que no van se quedan.
pub(crate) fn llevar(raiz: &Path, de: &Path, a: &Path, orden: &[u32]) -> Result<(), ErrorNucleo> {
    let (_, viejas) = leer(&fichero_de(raiz, de));
    let suyas: Vec<_> = viejas
        .vivas()
        .filter_map(|c| {
            let mut c = c.clone();
            let n = orden
                .iter()
                .position(|v| *v == c.ancla.pagina.unwrap_or(0))?;
            c.ancla.pagina = Some(n as u32);
            Some(c)
        })
        .collect();
    if !suyas.is_empty() {
        cambiar(&fichero_de(raiz, a), |p| {
            p.lista.extend(suyas);
            true
        })?;
    }
    Ok(())
}

fn ahora() -> i64 {
    crate::ahora_ms()
}

impl Nucleo {
    fn quien(&self) -> Quien {
        let aparato = self.identidad().map(|i| i.yo.codigo()).unwrap_or_default();
        Quien {
            autor: self.nombre.clone(),
            aparato,
        }
    }
}

#[uniffi::export]
impl Nucleo {
    /// **Las pegatinas del documento** `ruta` (las de pagina, que son las
    /// que pinta el lector de PDF y Office).
    pub fn pegatinas_del_documento(&self, ruta: String) -> Vec<PegatinaMac> {
        let f = fichero_de(self.ruta(), Path::new(&ruta));
        let (_, p) = leer(&f);
        p.vivas()
            .filter_map(|c| {
                // Las de un lienzo van en la escena, sin pagina.
                let pagina = c.ancla.pagina.unwrap_or(0);
                Some(PegatinaMac {
                    id: c.id.clone(),
                    tipo: c.tipo.nombre().into(),
                    emoji: c.tipo.emoji().into(),
                    color: c.tipo.color(),
                    pagina,
                    x: c.ancla.x?,
                    y: c.ancla.y?,
                    resuelta: c.resuelto,
                    entradas: c
                        .entradas()
                        .map(|e| EntradaMac {
                            autor: e.autor.clone(),
                            texto: e.texto.clone(),
                            cuando: e.cuando,
                        })
                        .collect(),
                })
            })
            .collect()
    }

    /// **Pega** una pegatina de `tipo` en la pagina `pagina` (desde 0), en
    /// `(x, y)` (puntos, y hacia abajo). Devuelve su id.
    pub fn poner_pegatina(
        &self,
        ruta: String,
        tipo: String,
        pagina: u32,
        x: f64,
        y: f64,
    ) -> Result<String, ErrorNucleo> {
        let f = fichero_de(self.ruta(), Path::new(&ruta));
        let quien = self.quien();
        let mut id = String::new();
        cambiar(&f, |p| {
            id = p.poner(
                Tipo::de_nombre(&tipo),
                ancla(Path::new(&ruta), pagina, x, y),
                &quien,
                ahora(),
            );
            true
        })?;
        Ok(id)
    }

    /// **Escribe en el minichat** de la pegatina `id`.
    pub fn escribir_en_pegatina(
        &self,
        ruta: String,
        id: String,
        texto: String,
    ) -> Result<bool, ErrorNucleo> {
        let f = fichero_de(self.ruta(), Path::new(&ruta));
        let quien = self.quien();
        cambiar(&f, |p| {
            p.escribir(&id, &quien, ahora(), &texto, Vec::new())
                .is_some()
        })
    }

    /// Resuelta o no.
    pub fn resolver_pegatina(
        &self,
        ruta: String,
        id: String,
        si: bool,
    ) -> Result<bool, ErrorNucleo> {
        let f = fichero_de(self.ruta(), Path::new(&ruta));
        cambiar(&f, |p| p.resolver(&id, si, ahora()))
    }

    /// Quita la pegatina (queda borrada, para que la quite en todos).
    pub fn quitar_pegatina(&self, ruta: String, id: String) -> Result<bool, ErrorNucleo> {
        let f = fichero_de(self.ruta(), Path::new(&ruta));
        cambiar(&f, |p| p.quitar(&id, ahora()))
    }

    /// La mueve a otro sitio de su pagina.
    pub fn mover_pegatina(
        &self,
        ruta: String,
        id: String,
        pagina: u32,
        x: f64,
        y: f64,
    ) -> Result<bool, ErrorNucleo> {
        let f = fichero_de(self.ruta(), Path::new(&ruta));
        let a = ancla(Path::new(&ruta), pagina, x, y);
        cambiar(&f, |p| p.mover(&id, a, ahora()))
    }
}

#[cfg(test)]
mod pruebas {

    #[test]
    fn una_pegatina_suelta_se_pone_se_escribe_y_se_quita() {
        let dir =
            std::env::temp_dir().join(format!("pindesk-mac-pegatinas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let doc = dir.join("plano.pdf");
        std::fs::write(&doc, b"%PDF-1.4\n%%EOF\n").unwrap();
        let n = crate::Nucleo::abrir(
            dir.join("datos").to_string_lossy().into(),
            "Mac de prueba".into(),
        )
        .unwrap();
        let ruta = doc.to_string_lossy().to_string();
        let id = n
            .poner_pegatina(ruta.clone(), "urgente".into(), 0, 100.0, 200.0)
            .unwrap();
        assert!(
            n.escribir_en_pegatina(ruta.clone(), id.clone(), "revisa esto".into())
                .unwrap()
        );
        let l = n.pegatinas_del_documento(ruta.clone());
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].pagina, l[0].x, l[0].y), (0, 100.0, 200.0));
        assert_eq!(l[0].entradas[0].texto, "revisa esto");
        // Al lado del documento, suelto (no es de un chat).
        assert!(dir.join("plano.pdf.pixpin-comentarios.json").is_file());
        // Caso negativo: quitada ya no se ve; escribir nada no cuenta.
        assert!(
            !n.escribir_en_pegatina(ruta.clone(), id.clone(), "  ".into())
                .unwrap()
        );
        assert!(n.quitar_pegatina(ruta.clone(), id).unwrap());
        assert!(n.pegatinas_del_documento(ruta).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn en_un_lienzo_suelto_va_en_la_escena_y_al_lado() {
        let dir = std::env::temp_dir().join(format!(
            "pindesk-mac-pegatinas-lienzo-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let dibujo = dir.join("idea.excalidraw");
        std::fs::write(&dibujo, b"{}").unwrap();
        let n = crate::Nucleo::abrir(
            dir.join("datos").to_string_lossy().into(),
            "Mac de prueba".into(),
        )
        .unwrap();
        let ruta = dibujo.to_string_lossy().to_string();
        let id = n
            .poner_pegatina(ruta.clone(), "nota".into(), 0, 120.0, -40.0)
            .unwrap();
        let t = std::fs::read_to_string(format!(
            "{ruta}{}",
            pindesk_comentarios::fichero::TERMINACION_SUELTA
        ))
        .unwrap();
        assert!(t.contains("escena"), "{t}");
        let p = n.pegatinas_del_documento(ruta.clone());
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].x, p[0].y), (120.0, -40.0));
        assert!(n.mover_pegatina(ruta.clone(), id, 0, 5.0, 6.0).unwrap());
        assert_eq!(n.pegatinas_del_documento(ruta)[0].x, 5.0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
