//! **Dibujar juntos** (SharePlay): lo que se manda en una llamada mientras
//! dos personas anotan el mismo documento o lienzo, cada una en su aparato.
//!
//! Vale para cualquier formato porque todos guardan lo dibujado igual: unos
//! ficheros pequenos junto al documento (`anot-<codigo>…`), que nunca se
//! toca. Aqui se mira que cambio en ellos y se manda **solo eso** (de un
//! dibujo, la raya nueva: `pindesk_sincro::nube::trazos`); lo que llega se
//! pone con la misma regla de juntar, y el visor abierto lo ensena solo.
//!
//! El codigo de cada fichero es distinto en cada aparato: viaja lo que va
//! detras (`-p0.excalidraw.gz`). Quien lleva los mensajes es Swift
//! (`Lienzo/DibujarJuntos.swift`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use pindesk_proyecto::vista::DiscoPc;
use pindesk_sincro::anotado as a;
use pindesk_sincro::canonico::Json;
use pindesk_sincro::disco::Disco;
use pindesk_sincro::fusion;
use pindesk_sincro::nube::trazos::{self, Conocido};
use pindesk_sincro::nube::vuelta::{comprimir, descomprimir};
use serde_json::{Value, json};

use crate::{ErrorNucleo, Nucleo};

const DIBUJO: &str = ".excalidraw.gz";
/// Lo que se ve en el documento. Lo del asistente, la voz y los adjuntos no
/// sale: es de cada uno.
const VIAJA: [&str; 8] = [
    DIBUJO,
    a::HOJA,
    ".marcas",
    ".espacios",
    a::COMENTARIOS,
    a::MARCOS,
    a::VISTAS,
    a::MARCAS_TEXTO,
];
/// Lo mas que se abre de lo que llega.
const TOPE: usize = 64 * 1024 * 1024;

#[derive(Default)]
struct Sabido {
    sello: Option<(SystemTime, u64)>,
    trazos: Conocido,
    /// De lo que no es un dibujo, el ultimo texto que tienen los dos.
    texto: Option<String>,
}

/// **Una sesion de dibujar juntos** sobre un documento o un lienzo.
#[derive(uniffi::Object)]
pub struct SesionJuntos {
    raiz: PathBuf,
    chat: String,
    /// `pins/draw/anot-<codigo>` o `pins/draw/<referencia>`.
    prefijo: String,
    sabido: Mutex<HashMap<String, Sabido>>,
}

fn sello(f: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(f).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Si `clave` (lo de detras del codigo) es de las que viajan. Llega de otra
/// persona: ni carpetas ni nombres raros.
fn vale(clave: &str) -> bool {
    clave.len() < 80
        && clave.starts_with(['-', '.'])
        && !clave.contains("..")
        && clave
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
        && VIAJA.iter().any(|t| clave.ends_with(t))
}

impl SesionJuntos {
    fn de(raiz: &Path, chat: String, prefijo: String) -> SesionJuntos {
        SesionJuntos {
            raiz: raiz.to_path_buf(),
            chat,
            prefijo,
            sabido: Mutex::default(),
        }
    }

    fn claves(&self, d: &DiscoPc) -> Vec<String> {
        let mut v: Vec<String> = d
            .anotado(&self.chat)
            .iter()
            .filter_map(|r| r.strip_prefix(&self.prefijo))
            .filter(|c| vale(c))
            .map(str::to_string)
            .collect();
        // Un lienzo no es «lo anotado» de nadie: se miran los suyos.
        for t in VIAJA {
            let hay = d.ruta(&self.chat, &format!("{}{t}", self.prefijo)).is_file();
            if hay && !v.iter().any(|c| c == t) {
                v.push(t.into());
            }
        }
        v.sort();
        v
    }

    fn mirar(&self, todo: bool) -> Vec<Vec<u8>> {
        let d = DiscoPc::nuevo(&self.raiz);
        let mut sabido = self.sabido.lock().unwrap_or_else(|e| e.into_inner());
        let mut salida = Vec::new();
        for c in self.claves(&d) {
            let rel = format!("{}{c}", self.prefijo);
            let s = sello(&d.ruta(&self.chat, &rel));
            let k = sabido.entry(c.clone()).or_default();
            if !todo && s.is_some() && s == k.sello {
                continue;
            }
            // Uno a medio escribir se lee la proxima vez.
            let Ok(texto) = d.texto_de(&self.chat, &rel) else {
                continue;
            };
            let sale = if c.ends_with(DIBUJO) {
                let Ok(escena) = serde_json::from_str::<Value>(&texto) else {
                    continue;
                };
                let nada = Conocido::default();
                let desde = if todo { &nada } else { &k.trazos };
                let delta = trazos::calcular(&c, "", desde, &escena);
                k.trazos = Conocido::de(&escena);
                delta.map(|d| json!({"c": c, "d": d}))
            } else if todo || k.texto.as_deref() != Some(&texto) {
                k.texto = Some(texto.clone());
                Some(json!({"c": c, "t": texto}))
            } else {
                None
            };
            k.sello = s;
            salida.extend(sale.map(|v| comprimir(&v.to_string())));
        }
        salida
    }
}

#[uniffi::export]
impl SesionJuntos {
    /// **Lo que cambio aqui** desde la ultima vez, listo para mandar.
    /// Barato si nada cambio (mira las fechas). Bloquea (disco).
    pub fn cambios(&self) -> Vec<Vec<u8>> {
        self.mirar(false)
    }

    /// Todo lo dibujado, para quien acaba de entrar.
    pub fn todo(&self) -> Vec<Vec<u8>> {
        self.mirar(true)
    }

    /// **Pone lo que llega**. Devuelve si cambio algo. Lo que no se entiende
    /// se ignora. Bloquea (disco).
    pub fn poner(&self, datos: Vec<u8>) -> Result<bool, ErrorNucleo> {
        use std::io::Read;
        // Sin fiarse de lo que pesa abierto.
        let mut abierto = Vec::new();
        let _ = flate2::read::GzDecoder::new(&datos[..])
            .take(TOPE as u64 + 1)
            .read_to_end(&mut abierto);
        if abierto.len() > TOPE {
            return Ok(false);
        }
        let Some(v) = descomprimir(&abierto)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        else {
            return Ok(false);
        };
        let Some(c) = v.get("c").and_then(Value::as_str).filter(|c| vale(c)) else {
            return Ok(false);
        };
        let d = DiscoPc::nuevo(&self.raiz);
        let rel = format!("{}{c}", self.prefijo);
        let ruta = d.ruta(&self.chat, &rel);
        let mut sabido = self.sabido.lock().unwrap_or_else(|e| e.into_inner());
        let k = sabido.entry(c.to_string()).or_default();
        // El visor puede guardar justo entre leer y escribir: otra vez.
        for _ in 0..5 {
            let antes = sello(&ruta);
            let mio = match antes {
                Some(_) => Some(d.texto_de(&self.chat, &rel)?),
                None => None,
            };
            let nuevo = if c.ends_with(DIBUJO) {
                let Some(delta) = v.get("d").filter(|x| trazos::es_delta(x)) else {
                    return Ok(false);
                };
                let mut escena = match &mio {
                    Some(t) => serde_json::from_str(t).map_err(|_| ErrorNucleo::Lienzo {
                        detalle: "lo dibujado aqui no se entiende".into(),
                    })?,
                    None => Value::Null,
                };
                let cambio = trazos::aplicar(&mut escena, delta);
                if sello(&ruta) != antes {
                    continue;
                }
                k.trazos.con(delta);
                cambio.then(|| escena.to_string())
            } else {
                let Some(t) = v.get("t").and_then(Value::as_str) else {
                    return Ok(false);
                };
                let junto = juntar(k.texto.as_deref(), mio.as_deref(), t);
                if sello(&ruta) != antes {
                    continue;
                }
                k.texto = Some(t.to_string());
                (mio.as_deref() != Some(&junto)).then_some(junto)
            };
            let Some(nuevo) = nuevo else {
                return Ok(false);
            };
            d.escribir_texto(&self.chat, &rel, &nuevo)?;
            return Ok(true);
        }
        Ok(false)
    }
}

/// Lo que no es un dibujo: si solo cambio el otro, lo suyo; si los dos, se
/// junta (si es JSON) o gana lo que llega.
fn juntar(base: Option<&str>, mio: Option<&str>, suyo: &str) -> String {
    let Some(mio) = mio.filter(|m| Some(*m) != base && *m != suyo) else {
        return suyo.into();
    };
    let json = |t: &str| {
        serde_json::from_str::<Value>(t)
            .ok()
            .filter(|v| v.is_object() || v.is_array())
            .map(|v| Json::de_valor(&v))
    };
    let (Some(m), Some(s)) = (json(mio), json(suyo)) else {
        return suyo.into();
    };
    fusion::json(
        base.and_then(json).as_ref(),
        Some(&m),
        Some(&s),
        &fusion::Criterio::default(),
        &mut fusion::Cuenta::default(),
    )
    .map_or_else(|| suyo.into(), |j| j.a_texto())
}

#[uniffi::export]
impl Nucleo {
    /// Para dibujar juntos sobre un documento de un chat (`nil`: no es de un
    /// chat, o es el PDF de un proyecto, que reparte sus hojas en lienzos).
    pub fn juntos_en_documento(
        &self,
        ruta: String,
    ) -> Option<std::sync::Arc<SesionJuntos>> {
        let x = pindesk_proyecto::anotado::adjunto_de(self.ruta(), Path::new(&ruta))?;
        let prefijo = format!("{}/{}{}", a::CARPETA, a::PREFIJO, x.uid);
        Some(SesionJuntos::de(self.ruta(), x.chat, prefijo).into())
    }

    /// Para dibujar juntos en un lienzo de la ficha `ficha`.
    pub fn juntos_en_lienzo(
        &self,
        ficha: String,
        referencia: String,
    ) -> Option<std::sync::Arc<SesionJuntos>> {
        crate::editor::validar_nombre(&referencia).ok()?;
        let chat = pindesk_proyecto::vista::chat_de_ficha(self.ruta(), &ficha)?;
        let prefijo = format!("{}/{referencia}", a::CARPETA);
        Some(SesionJuntos::de(self.ruta(), chat, prefijo).into())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::FasePuntero;
    use std::sync::Arc;

    fn raya(ed: &crate::EditorLienzo, y: f32) {
        ed.puntero(FasePuntero::Pulsar, 100.0, y, None, 0, 1.0);
        ed.puntero(FasePuntero::Mover, 200.0, y + 30.0, None, 0, 1.0);
        ed.puntero(FasePuntero::Mover, 300.0, y, None, 0, 1.0);
        ed.puntero(FasePuntero::Soltar, 300.0, y, None, 0, 1.0);
        assert!(ed.guardar().unwrap());
    }

    fn pasar(de: &SesionJuntos, a: &SesionJuntos) -> usize {
        let v = de.cambios();
        let n = v.iter().map(Vec::len).sum();
        for x in v {
            a.poner(x).unwrap();
        }
        n
    }

    fn banco(n: &str) -> (PathBuf, Arc<Nucleo>, Arc<Nucleo>) {
        let base = std::env::temp_dir().join(format!("pixpin-juntos-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let abrir = |x: &str| {
            Nucleo::abrir(base.join(x).to_string_lossy().into_owned(), x.into()).unwrap()
        };
        let (a, b) = (abrir("a"), abrir("b"));
        (base, a, b)
    }

    #[test]
    fn dos_anotan_el_mismo_pdf_y_cada_uno_ve_lo_del_otro() {
        let (base, a, b) = banco("pdf");
        let pdf = base.join("plano.pdf");
        std::fs::write(&pdf, b"%PDF-1.4 de prueba").unwrap();
        let lado = |n: &Nucleo| {
            let chat = n.crear_chat("Obra".into()).unwrap().id;
            let m = n
                .adjuntar(chat.clone(), pdf.to_string_lossy().into_owned(), None)
                .unwrap();
            let ruta = pindesk_proyecto::vista::ruta_real(n.ruta(), &chat, m.ruta.as_deref().unwrap())
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (n.juntos_en_documento(ruta.clone()).unwrap(), ruta)
        };
        let ((sa, ra), (sb, rb)) = (lado(&a), lado(&b));
        let hoja = |n: &Nucleo, r: &str| n.anotar_hoja(r.into(), 0, 2000.0).unwrap();
        // A ya tenia algo dibujado: B lo recibe al entrar.
        raya(&hoja(&a, &ra), 100.0);
        for x in sa.todo() {
            sb.poner(x).unwrap();
        }
        assert_eq!(hoja(&b, &rb).cuantos_elementos(), 1);
        assert!(sb.cambios().is_empty(), "lo recibido no se devuelve");
        // Los dos a la vez.
        raya(&hoja(&a, &ra), 500.0);
        raya(&hoja(&b, &rb), 900.0);
        let peso = pasar(&sa, &sb);
        assert!(peso > 0 && peso < 3_000, "solo la raya: {peso} B");
        pasar(&sb, &sa);
        assert_eq!(hoja(&a, &ra).cuantos_elementos(), 3);
        assert_eq!(hoja(&b, &rb).cuantos_elementos(), 3);
        assert_eq!(pasar(&sa, &sb) + pasar(&sb, &sa), 0, "no dan vueltas");
        assert_eq!(std::fs::read(&ra).unwrap(), std::fs::read(&pdf).unwrap());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn en_un_lienzo_tambien_y_borrar_se_ve() {
        let (base, a, b) = banco("lienzo");
        let lado = |n: &Nucleo| {
            let chat = n.crear_chat("Obra".into()).unwrap().id;
            let r = n.crear_lienzo(chat.clone(), None).unwrap().referencia.unwrap();
            let s = n.juntos_en_lienzo(chat.clone(), r.clone()).unwrap();
            (s, n.editar_lienzo(chat, r).unwrap())
        };
        let ((sa, ea), (sb, eb)) = (lado(&a), lado(&b));
        raya(&ea, 100.0);
        pasar(&sa, &sb);
        assert!(eb.traer_del_disco().unwrap());
        assert_eq!(eb.cuantos_elementos(), 1);
        raya(&eb, 400.0);
        pasar(&sb, &sa);
        assert!(ea.traer_del_disco().unwrap());
        assert_eq!(ea.cuantos_elementos(), 2);
        // A borra lo suyo de antes: se va en los dos.
        ea.seleccionar_todo();
        assert!(ea.borrar_seleccion());
        assert!(ea.guardar().unwrap());
        pasar(&sa, &sb);
        assert!(eb.traer_del_disco().unwrap());
        assert_eq!(eb.cuantos_elementos(), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn lo_que_llega_no_sale_de_su_sitio() {
        for mala in [
            "/../../ajustes.marcas",
            "-p0/../x.excalidraw.gz",
            "-..marcas",
            ".asistente.json",
            "x.marcas",
            "-p0.sh",
        ] {
            assert!(!vale(mala), "{mala}");
        }
        assert!(vale("-p12.excalidraw.gz") && vale(".marcas"));
        let (base, a, _) = banco("raro");
        let chat = a.crear_chat("Obra".into()).unwrap().id;
        let r = a.crear_lienzo(chat.clone(), None).unwrap().referencia.unwrap();
        let s = a.juntos_en_lienzo(chat, r).unwrap();
        for m in [
            b"hola".to_vec(),
            comprimir("{}"),
            comprimir(r#"{"c":"/../x.marcas","t":"x"}"#),
            comprimir(r#"{"c":".excalidraw.gz","d":{"elementos":[]}}"#),
        ] {
            assert!(!s.poner(m).unwrap());
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
