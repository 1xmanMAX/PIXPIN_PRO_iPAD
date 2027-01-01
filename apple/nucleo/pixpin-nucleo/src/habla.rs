//! **La voz de la app: Pokka Mini** (el usuario, 1-ene-2027: «el que más me
//! gustó… impleméntalo»). Lee en el aparato, en Rust y en los nucleos del
//! procesador (`librerias/voz-pokka`):
//!
//! - El modelo no va en la app: [`pokka_faltan`] dice que bajar y
//!   [`pokka_guardar`] lo comprueba.
//! - [`HablaPokka::decir`]: un texto a audio segun sale, con la palabra que suena
//!   en cada momento.
//! - [`HablaPokka::copiar`]: una voz nueva de 5 a 10 segundos de grabacion.
//! - [`HablaPokka::afinar`]: con cuantos nucleos va mejor este aparato.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use voz_pokka::{ANCHO, Habla, VOCES};

use crate::ErrorNucleo;
use crate::oido::FicheroDeVoz;

const REVISION: &str = "1d01f1defb43f71f35869675f0dd00be3a366ed1";

struct F {
    nombre: &'static str,
    bytes: u64,
    sha: &'static str,
}

const FICHEROS: &[F] = &[
    F { nombre: "config.json", bytes: 1_687, sha: "315296e750449ce832c087687698a7d61ffd7b29407d9e45d9b91c1812931cdf" },
    F { nombre: "tokenizer-v5.json", bytes: 961_201, sha: "631b948cc618319785a833f1d210b2d4c4278e7a2690cc0d559578e771036b46" },
    F { nombre: "assets/en_us.json.gz", bytes: 1_347_651, sha: "321b89f9cb51f374bee52c06d29a12af8bace6319266568d37c61185163f99b0" },
    F { nombre: "assets/en_pos.bin.gz", bytes: 1_217_674, sha: "bc01b62dbef62ebc5620f0b43671598dd4b2543bba663fc7e4ff4c46a21f5327" },
    F { nombre: "assets/fr_ipa.json.gz", bytes: 1_087_353, sha: "48d90776a0cbcf27e947a4a48f24c73117ae3a2aba37d53ea1568740a9e3dae9" },
    F { nombre: "model.safetensors", bytes: 151_480_484, sha: "67bc4bab4f51d418e4252bb4cdacfe4f68e52df6de38977519cc12731d7d869c" },
];

/// El nombre de la carpeta de esta version del modelo.
#[uniffi::export]
pub fn pokka_revision() -> String {
    REVISION[..12].into()
}

/// **Lo que falta por bajar** en `carpeta`; vacio, esta todo.
#[uniffi::export]
pub fn pokka_faltan(carpeta: String) -> Vec<FicheroDeVoz> {
    let dir = Path::new(&carpeta);
    FICHEROS
        .iter()
        .filter(|f| !std::fs::metadata(dir.join(f.nombre)).is_ok_and(|m| m.len() == f.bytes))
        .map(|f| FicheroDeVoz {
            nombre: f.nombre.into(),
            bytes: f.bytes,
            sitios: vec![format!("https://huggingface.co/bgub/pokka/resolve/{REVISION}/pokka-mini-q8/{}", f.nombre)],
        })
        .collect()
}

/// **Comprueba lo bajado** en `ruta` y lo pone en su sitio. Lo que no cuadra con
/// su sha256 no entra.
#[uniffi::export]
pub fn pokka_guardar(ruta: String, carpeta: String, nombre: String) -> Result<(), ErrorNucleo> {
    let f = FICHEROS.iter().find(|f| f.nombre == nombre).ok_or_else(|| ErrorNucleo::NoExiste { que: nombre.clone() })?;
    let mut de = std::fs::File::open(&ruta)?;
    let (mut sha, mut n, mut b) = (Sha256::new(), 0u64, vec![0u8; 1 << 20]);
    loop {
        let k = de.read(&mut b)?;
        if k == 0 {
            break;
        }
        sha.update(&b[..k]);
        n += k as u64;
    }
    let sha: String = sha.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if n != f.bytes || sha != f.sha {
        return Err(ErrorNucleo::Argumento { detalle: format!("{nombre}: lo bajado no es el fichero de verdad") });
    }
    let destino = PathBuf::from(carpeta).join(f.nombre);
    if let Some(d) = destino.parent() {
        std::fs::create_dir_all(d)?;
    }
    let parte = destino.with_extension("parte");
    if std::fs::rename(&ruta, &parte).is_err() {
        std::fs::copy(&ruta, &parte)?;
    }
    std::fs::rename(&parte, &destino)?;
    Ok(())
}

/// Una de las voces que trae.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VozDePokka {
    pub id: String,
    pub idioma: String,
    pub mujer: bool,
}

#[uniffi::export]
pub fn pokka_voces() -> Vec<VozDePokka> {
    VOCES.iter().map(|v| VozDePokka { id: v.0.into(), idioma: v.1.into(), mujer: v.2 }).collect()
}

/// Una palabra que suena: cuando (en muestras de 24 kHz desde el principio) y
/// donde esta en el texto (UTF-16, como lo cuenta Swift).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PalabraHablada {
    pub muestra: u64,
    pub desde: u32,
    pub largo: u32,
}

/// Quien recibe el audio: coma flotante de 32 bits, un canal, 24 kHz. Devuelve
/// si se sigue.
#[uniffi::export(callback_interface)]
pub trait OyenteDeHabla: Send + Sync {
    fn trozo(&self, pcm: Vec<u8>, palabras: Vec<PalabraHablada>) -> bool;
}

/// Con cuantos nucleos va mejor, y cuantas veces mas deprisa que el habla.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Afinado {
    pub nucleos: u32,
    pub veces: f64,
}

fn falla(detalle: impl ToString) -> ErrorNucleo {
    ErrorNucleo::Asistente { detalle: detalle.to_string() }
}

fn numeros(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

fn bytes(x: &[f32]) -> Vec<u8> {
    x.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// De bytes a UTF-16, de corrido.
struct EnUtf16<'a> {
    t: &'a str,
}

impl EnUtf16<'_> {
    fn de(&self, i: usize) -> u32 {
        self.t.get(..i).unwrap_or(self.t).encode_utf16().count() as u32
    }
}

/// **El modelo abierto.** Unos 250 MB mientras vive: la app lo suelta al rato
/// de no usarlo.
#[derive(uniffi::Object)]
pub struct HablaPokka {
    habla: Habla,
}

#[uniffi::export]
impl HablaPokka {
    /// Abre lo bajado en `carpeta`. `nucleos`: lo que dijo `afinar` (0, sin
    /// afinar: los grandes).
    #[uniffi::constructor]
    pub fn abrir(carpeta: String, nucleos: u32) -> Result<Arc<Self>, ErrorNucleo> {
        let habla = Habla::abrir(&carpeta).map_err(falla)?;
        if nucleos > 0 {
            voz_pokka::nucleos(nucleos as usize);
        }
        Ok(Arc::new(HablaPokka { habla }))
    }

    /// **Dice `texto`** en `idioma` con `voz` (el nombre de una de las que trae)
    /// o con una `copiada`. Vuelve al acabar o cuando el oyente dice que no.
    pub fn decir(&self, texto: String, idioma: String, voz: String, copiada: Option<Vec<u8>>, oyente: Box<dyn OyenteDeHabla>) -> Result<(), ErrorNucleo> {
        let v = match copiada {
            Some(b) => numeros(&b),
            None => voz_pokka::voz(&voz).map_err(falla)?,
        };
        let u = EnUtf16 { t: &texto };
        self.habla
            .decir(&texto, &idioma, &v, |pcm, palabras| {
                let p = palabras
                    .into_iter()
                    .map(|p| {
                        let desde = u.de(p.ini);
                        PalabraHablada { muestra: p.muestra as u64, desde, largo: u.de(p.fin) - desde }
                    })
                    .collect();
                oyente.trozo(bytes(pcm), p)
            })
            .map_err(falla)
    }

    /// **Copia una voz** de una grabacion (24 kHz, un canal, coma flotante). Lo
    /// que devuelve (unos kB) es lo que se guarda y se da en `decir`.
    pub fn copiar(&self, pcm: Vec<u8>) -> Result<Vec<u8>, ErrorNucleo> {
        let v = self.habla.copiar(&numeros(&pcm)).map_err(falla)?;
        debug_assert!(v.len().is_multiple_of(ANCHO));
        Ok(bytes(&v))
    }

    pub fn afinar(&self, idioma: String) -> Result<Afinado, ErrorNucleo> {
        let v = voz_pokka::voz(if idioma == "en" { "en-us-f" } else { "es" }).map_err(falla)?;
        let (nucleos, veces) = self.habla.afinar(if idioma == "en" { "en" } else { "es" }, &v).map_err(falla)?;
        Ok(Afinado { nucleos: nucleos as u32, veces })
    }
}

/// **Por donde cortar lo que la IA va escribiendo** para empezar a decirlo ya:
/// cuantas letras (UTF-16) de `texto` se pueden decir sin esperar mas. La
/// `primera` vez basta media frase; despues, frases enteras (o un trozo largo
/// hasta una coma), que suenan mas seguidas. 0: aun no.
#[uniffi::export]
pub fn hasta_donde_decir(texto: String, primera: bool) -> u32 {
    let c: Vec<(usize, char)> = texto.char_indices().collect();
    let palabras = |i: usize| texto[..i].split_whitespace().count();
    // Un punto solo acaba si detras hay un blanco (no en «3.5» ni en «plano.dwg»)
    // y delante no hay una abreviatura ni un numero de lista.
    let acaba = |k: usize| {
        let (i, s) = c[k];
        let sigue = c.get(k + 1).map(|x| x.1);
        if s == '\n' {
            return true;
        }
        if !matches!(s, '.' | '!' | '?' | '…' | ':' | ';') || !sigue.is_some_and(char::is_whitespace) {
            return false;
        }
        if s != '.' {
            return true;
        }
        let ultima = texto[..i].rsplit(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
        let corta = ["ing", "sr", "sra", "dr", "dra", "arq", "lic", "aprox", "etc", "fig", "cap", "pág", "art", "núm", "no", "ej", "mr", "ms", "vs", "s", "n", "m", "a", "p"];
        !(ultima.chars().all(|c| c.is_ascii_digit()) && !ultima.is_empty() && palabras(i) <= 1)
            && !corta.contains(&ultima.to_lowercase().as_str())
    };
    let pausa = |k: usize| matches!(c[k].1, ',' | ')' | '—' | '–') && c.get(k + 1).is_some_and(|x| x.1.is_whitespace());
    let hasta = |k: usize| texto[..c[k].0 + c[k].1.len_utf8()].encode_utf16().count() as u32;
    let util = |k: usize| texto[..c[k].0].chars().any(char::is_alphanumeric);
    if primera {
        // La primera pausa que haya; sin ninguna, a las nueve palabras.
        if let Some(k) = (0..c.len()).find(|&k| util(k) && (acaba(k) || (pausa(k) && palabras(c[k].0) >= 2))) {
            return hasta(k);
        }
        return match (0..c.len()).rfind(|&k| c[k].1.is_whitespace()) {
            Some(k) if palabras(c[k].0) >= 9 => hasta(k),
            _ => 0,
        };
    }
    // Despues, todo lo acabado de una vez; y si una frase se alarga, hasta su
    // ultima coma.
    if let Some(k) = (0..c.len()).rfind(|&k| util(k) && acaba(k)) {
        return hasta(k);
    }
    match (0..c.len()).rfind(|&k| pausa(k)) {
        Some(k) if palabras(c[k].0) >= 14 => hasta(k),
        _ => 0,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn se_empieza_a_decir_enseguida_y_luego_por_frases() {
        let h = |t: &str, p: bool| {
            let n = hasta_donde_decir(t.into(), p) as usize;
            String::from_utf16(&t.encode_utf16().take(n).collect::<Vec<_>>()).unwrap()
        };
        assert_eq!(h("Claro", true), "");
        assert_eq!(h("Claro, te lo", true), "");
        assert_eq!(h("Claro que sí, te lo", true), "Claro que sí,");
        assert_eq!(h("El gráfico muestra cómo se dobla la viga en el", true), "El gráfico muestra cómo se dobla la viga en ");
        assert_eq!(h("Mide 3.5", true), "");
        assert_eq!(h("Mide 3.5 m. El", true), "");
        assert_eq!(h("Mide 3.5 metros. El", true), "Mide 3.5 metros.");
        assert_eq!(h("Habla con el Ing. Ramos hoy. Y", false), "Habla con el Ing. Ramos hoy.");
        assert_eq!(h("Está en el plano.dwg de ayer", false), "");
        assert_eq!(h("Uno. Dos. Tres", false), "Uno. Dos.");
        assert_eq!(h("1. Medir el eje", false), "");
        assert_eq!(h("", true), "");
    }

    #[test]
    fn lo_que_no_cuadra_no_entra() {
        let d = std::env::temp_dir().join(format!("pindesk-habla-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let c = d.display().to_string();
        assert_eq!(pokka_faltan(c.clone()).len(), FICHEROS.len());
        let malo = d.join("bajado");
        std::fs::write(&malo, b"no soy yo").unwrap();
        assert!(pokka_guardar(malo.display().to_string(), c.clone(), "config.json".into()).is_err());
        assert!(pokka_guardar(malo.display().to_string(), c, "../fuera".into()).is_err());
        assert!(HablaPokka::abrir(d.display().to_string(), 0).is_err());
        for v in pokka_voces() {
            let x = voz_pokka::voz(&v.id).unwrap();
            assert!(!x.is_empty() && x.len() % ANCHO == 0, "{}", v.id);
        }
        let _ = std::fs::remove_dir_all(d);
    }

    /// Con `POKKA_PRUEBA=<carpeta del modelo>`: habla, senala y copia de verdad.
    #[test]
    fn habla_de_verdad() {
        let Ok(c) = std::env::var("POKKA_PRUEBA") else { return };
        struct O(Arc<Mutex<(usize, Vec<PalabraHablada>, Vec<u8>)>>, usize);
        impl OyenteDeHabla for O {
            fn trozo(&self, pcm: Vec<u8>, p: Vec<PalabraHablada>) -> bool {
                let mut d = self.0.lock().unwrap();
                d.0 += 1;
                d.1.extend(p);
                d.2.extend(pcm);
                d.0 < self.1
            }
        }
        let h = HablaPokka::abrir(c, 0).unwrap();
        let t = "¿Cuánto mide? La viga del eje B mide 4.25 m y lleva f'c = 210 kg/cm².";
        let d = Arc::new(Mutex::new(Default::default()));
        h.decir(t.into(), "es".into(), "es".into(), None, Box::new(O(d.clone(), usize::MAX))).unwrap();
        let x = std::mem::take(&mut *d.lock().unwrap());
        let u: Vec<u16> = t.encode_utf16().collect();
        let dichas: Vec<String> =
            x.1.iter().map(|p| String::from_utf16(&u[p.desde as usize..(p.desde + p.largo) as usize]).unwrap()).collect();
        assert_eq!(dichas.first().unwrap(), "Cuánto");
        assert!(dichas.iter().any(|p| p == "f'c") && dichas.iter().any(|p| p == "viga"), "{dichas:?}");
        assert!(x.1.windows(2).all(|p| p[0].muestra <= p[1].muestra), "{:?}", x.1);
        assert!(x.1.last().unwrap().muestra as usize <= x.2.len() / 4);
        // Callarlo a medias.
        h.decir(t.into(), "es".into(), "es-m".into(), None, Box::new(O(d.clone(), 2))).unwrap();
        assert_eq!(d.lock().unwrap().0, 2);
        // La voz copiada, de lo que acaba de decir.
        let v = h.copiar(x.2).unwrap();
        assert!(v.len() % (ANCHO * 4) == 0 && v.len() > 30 * ANCHO * 4);
        d.lock().unwrap().0 = 0;
        h.decir("Hola.".into(), "es".into(), String::new(), Some(v), Box::new(O(d.clone(), usize::MAX))).unwrap();
        assert!(h.copiar(vec![0; 48_000]).is_err());
        let a = h.afinar("es".into()).unwrap();
        assert!(a.nucleos >= 1 && a.veces > 0.5, "{a:?}");
    }
}
