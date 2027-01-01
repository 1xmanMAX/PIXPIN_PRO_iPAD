//! **El oido de la app: TinyASR** (el usuario, 1-ene-2027: «que lo implementes
//! de la misma forma que en Android… con la deteccion de dos idiomas a la
//! vez»). Es la misma libreria que Android (`librerias/voz-tinyasr`,
//! Apache-2.0) y sus mismas reglas (`CatalogoTinyAsr`, `MotorTinyAsr`):
//!
//! - Los modelos no van en la app: [`tinyasr_ficheros`] dice cuales hacen falta
//!   para los idiomas elegidos y [`tinyasr_guardar`] los comprueba y los abre.
//! - [`CortadorDeVoz`]: del microfono (o de un archivo) a frases enteras.
//! - [`OidoTiny`]: cada frase a texto, con dos idiomas en la misma si hace falta.
//! - [`voz_dos_idiomas`]: lo mismo para el reconocedor de Apple, que solo
//!   entiende un idioma: se le hace oir en los dos y se queda, trozo a trozo,
//!   lo que entendio mas seguro.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use voz_tinyasr::{Cortador, HERCIOS, Voz, Word, dos};

use crate::ErrorNucleo;

const REVISION: &str = "388ffb2eb7d3ba39d9c6b39272f2d6a47b1dc454";
const REVISION_HF: &str = "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239";
/// Cuatro caminos a la vez (el de fabrica de TinyASR).
const HAZ: usize = 4;

struct F {
    nombre: &'static str,
    bytes: u64,
    sha: &'static str,
    abierto: u64,
}
struct M {
    idiomas: &'static [&'static str],
    f: F,
}

/// Silero: cuando se habla.
const VOZ: F = F { nombre: "silero_vad.onnx", bytes: 1_936_861, sha: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13", abierto: 2_204_103 };
/// Que idioma se habla (solo con dos).
const OREJA: F = F { nombre: "tinylid.bin", bytes: 3_878_012, sha: "3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79", abierto: 4_443_098 };
/// Por orden de preferencia: el primero que sabe un idioma es el suyo.
const MODELOS: &[M] = &[
    M { idiomas: &["en", "es", "it", "pt"], f: F { nombre: "en-es-it-pt.tzf", bytes: 32_201_841, sha: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20", abierto: 36_923_569 } },
    M { idiomas: &["fr", "de"], f: F { nombre: "fr-de.tzf", bytes: 32_274_593, sha: "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226", abierto: 37_013_290 } },
    M { idiomas: &["en", "ru", "uk"], f: F { nombre: "en-ru-uk.tzf", bytes: 33_400_935, sha: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53", abierto: 38_257_705 } },
    M { idiomas: &["fa"], f: F { nombre: "fa.tzf", bytes: 35_815_700, sha: "aaec798b1752cac92070a21f76ade1eb5773d118990345006f92891978a81514", abierto: 40_114_515 } },
    M { idiomas: &["bn"], f: F { nombre: "bn.tzf", bytes: 35_834_382, sha: "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791", abierto: 40_115_488 } },
    M { idiomas: &["am"], f: F { nombre: "am.tzf", bytes: 36_730_123, sha: "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827", abierto: 41_182_851 } },
    M { idiomas: &["ar"], f: F { nombre: "ar.tzf", bytes: 31_288_207, sha: "5fe1ead077de58c3ad899b9ca8f25bf64797872ca8f8a380d41a8ed927e8cbb4", abierto: 47_732_701 } },
    M { idiomas: &["be"], f: F { nombre: "be.tzf", bytes: 36_771_925, sha: "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744", abierto: 41_182_431 } },
    M { idiomas: &["bg", "sr", "hr", "bs", "sl", "mk"], f: F { nombre: "bg-sr-hr-bs-sl-mk.tzf", bytes: 36_792_926, sha: "633afa5ce0d5f8395bf340c40d74135e8c688e9039d7a29b2f3793ceb1fe55a9", abierto: 41_178_617 } },
    M { idiomas: &["el"], f: F { nombre: "el.tzf", bytes: 35_845_004, sha: "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361", abierto: 40_113_843 } },
    M { idiomas: &["en", "fa"], f: F { nombre: "en-fa.tzf", bytes: 30_111_631, sha: "026ec5da9f9eede7619f2c18e1fe2766a389dd6368f998572d2edc7cb9e36411", abierto: 34_619_127 } },
    M { idiomas: &["en", "km"], f: F { nombre: "en-km.tzf", bytes: 30_127_841, sha: "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590", abierto: 34_618_350 } },
    M { idiomas: &["gu", "bn", "pa", "si", "or", "as"], f: F { nombre: "gu-bn-pa-si-or-as.tzf", bytes: 38_290_793, sha: "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d", abierto: 42_788_832 } },
    M { idiomas: &["he"], f: F { nombre: "he.tzf", bytes: 37_799_563, sha: "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365", abierto: 42_249_722 } },
    M { idiomas: &["hi", "mr", "ur"], f: F { nombre: "hi-mr-ur.tzf", bytes: 31_845_599, sha: "5f537351717b1770462a9d5b5c073e02a8f861b7610afcf517f7b7127cff3840", abierto: 42_916_681 } },
    M { idiomas: &["hu", "fi", "et"], f: F { nombre: "hu-fi-et.tzf", bytes: 37_774_766, sha: "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353", abierto: 42_240_304 } },
    M { idiomas: &["id", "ms"], f: F { nombre: "id-ms.tzf", bytes: 31_307_751, sha: "6182c427226c7ac59e92690fb86cde8414eba8ecb41af1d048bfb19d0e552756", abierto: 37_020_915 } },
    M { idiomas: &["ja"], f: F { nombre: "ja.tzf", bytes: 38_764_152, sha: "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7", abierto: 43_302_166 } },
    M { idiomas: &["ka", "hy"], f: F { nombre: "ka-hy.tzf", bytes: 36_813_389, sha: "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b", abierto: 41_183_471 } },
    M { idiomas: &["kk", "ky"], f: F { nombre: "kk-ky.tzf", bytes: 37_766_871, sha: "8cebf29c2f128fbbeed46a93681f47303dc80d0418a723671ba56fe2c2da1f06", abierto: 42_249_763 } },
    M { idiomas: &["ko"], f: F { nombre: "ko.tzf", bytes: 37_771_646, sha: "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0", abierto: 42_241_406 } },
    M { idiomas: &["ku"], f: F { nombre: "ku.tzf", bytes: 36_787_172, sha: "9036cad19914bbdef6e57e75632c397bfea8a38fa2c247ac07098deb73e4b04a", abierto: 41_178_347 } },
    M { idiomas: &["lt", "lv"], f: F { nombre: "lt-lv.tzf", bytes: 36_807_639, sha: "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991", abierto: 41_175_992 } },
    M { idiomas: &["mn"], f: F { nombre: "mn.tzf", bytes: 36_715_471, sha: "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295", abierto: 41_184_009 } },
    M { idiomas: &["my"], f: F { nombre: "my.tzf", bytes: 35_838_550, sha: "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce", abierto: 40_117_529 } },
    M { idiomas: &["nl", "sv", "no", "da", "is", "af"], f: F { nombre: "nl-sv-no-da-is-af.tzf", bytes: 38_278_216, sha: "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234", abierto: 42_774_575 } },
    M { idiomas: &["pl", "cs", "sk"], f: F { nombre: "pl-cs-sk.tzf", bytes: 31_813_790, sha: "571550b959e5214de3d8426db75cf108eda63bb532795200c32f0838fbb91849", abierto: 39_697_123 } },
    M { idiomas: &["ro", "sq"], f: F { nombre: "ro-sq.tzf", bytes: 36_809_390, sha: "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91", abierto: 41_175_750 } },
    M { idiomas: &["ta", "te", "kn", "ml"], f: F { nombre: "ta-te-kn-ml.tzf", bytes: 38_749_394, sha: "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853", abierto: 43_324_246 } },
    M { idiomas: &["tg"], f: F { nombre: "tg.tzf", bytes: 36_742_404, sha: "33eaf337b15c98673606e8865be06aa5847c329aed16fd623ac80cdf46592785", abierto: 41_182_427 } },
    M { idiomas: &["th", "lo"], f: F { nombre: "th-lo.tzf", bytes: 36_804_890, sha: "eb8454822468b5d6b84846cd51ad92b1714278d435cefb818f8b43de68916e5c", abierto: 41_183_271 } },
    M { idiomas: &["tk"], f: F { nombre: "tk.tzf", bytes: 36_778_359, sha: "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967", abierto: 41_178_490 } },
    M { idiomas: &["tr", "az"], f: F { nombre: "tr-az.tzf", bytes: 31_313_514, sha: "84120b4649fa4d0d44888ef149d03cac9e4cdfd895d3dd17739f07cc63c85f67", abierto: 37_020_527 } },
    M { idiomas: &["tt", "ba"], f: F { nombre: "tt-ba.tzf", bytes: 37_754_690, sha: "ef115fb5378a2dfed47504c39383fb64a57561fdc417044e1732a2959b7feb7c", abierto: 42_248_672 } },
    M { idiomas: &["en", "uz"], f: F { nombre: "uz.tzf", bytes: 34_192_850, sha: "525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6", abierto: 39_151_265 } },
    M { idiomas: &["vi"], f: F { nombre: "vi.tzf", bytes: 36_794_081, sha: "3181dd5e2382c447fb09e204b90dd43f5cf93d44dab32ee20bb2b162cee139bb", abierto: 41_179_177 } },
    M { idiomas: &["yue"], f: F { nombre: "yue.tzf", bytes: 39_728_127, sha: "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e", abierto: 44_359_429 } },
    M { idiomas: &["zh"], f: F { nombre: "zh.tzf", bytes: 37_248_441, sha: "5c381dab6ed388ac485c957835e3fe0d67edaebf00c98163b0666dabab478eea", abierto: 49_852_403 } },
];

/// Un fichero que bajar (`.gz`) y lo que ocupa abierto.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FicheroDeVoz {
    pub nombre: String,
    pub bytes: u64,
    /// De donde, en orden.
    pub sitios: Vec<String>,
}

/// «es-PE» → «es».
fn codigo(idioma: &str) -> String {
    idioma.split(['-', '_']).next().unwrap_or("").trim().to_lowercase()
}

fn de(idioma: &str) -> Option<&'static M> {
    MODELOS.iter().find(|m| m.idiomas.contains(&idioma))
}

/// Con que se oye: los idiomas que sabe y el modelo de cada uno (uno que sepa
/// los dos, si lo hay). Si uno no lo sabe, con el otro.
fn plan(primero: &str, segundo: Option<&str>) -> Vec<(String, &'static M)> {
    let a = codigo(primero);
    let b = segundo.map(codigo).filter(|b| !b.is_empty() && *b != a);
    if let Some(b) = &b
        && let Some(m) = MODELOS.iter().find(|m| m.idiomas.contains(&a.as_str()) && m.idiomas.contains(&b.as_str()))
    {
        return vec![(a, m), (b.clone(), m)];
    }
    [Some(a), b].into_iter().flatten().filter_map(|i| de(&i).map(|m| (i, m))).collect()
}

fn ficheros(p: &[(String, &'static M)]) -> Vec<&'static F> {
    let mut v = vec![&VOZ];
    if p.len() > 1 {
        v.push(&OREJA);
    }
    for (_, m) in p {
        if !v.iter().any(|f| f.nombre == m.f.nombre) {
            v.push(&m.f);
        }
    }
    v
}

fn esta(carpeta: &Path, f: &F) -> bool {
    std::fs::metadata(carpeta.join(f.nombre)).is_ok_and(|m| m.len() == f.abierto)
}

/// El nombre de la carpeta de esta version de los modelos.
#[uniffi::export]
pub fn tinyasr_revision() -> String {
    REVISION[..12].into()
}

/// Los idiomas que sabe («es», «en»…).
#[uniffi::export]
pub fn tinyasr_idiomas() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for i in MODELOS.iter().flat_map(|m| m.idiomas) {
        if !v.iter().any(|x| x == i) {
            v.push(i.to_string());
        }
    }
    v
}

/// **Lo que falta por bajar** en `carpeta` para oir esos idiomas. `None`: no
/// sabe ninguno.
#[uniffi::export]
pub fn tinyasr_faltan(carpeta: String, primero: String, segundo: Option<String>) -> Option<Vec<FicheroDeVoz>> {
    let p = plan(&primero, segundo.as_deref());
    if p.is_empty() {
        return None;
    }
    Some(
        ficheros(&p)
            .into_iter()
            .filter(|f| !esta(Path::new(&carpeta), f))
            .map(|f| FicheroDeVoz {
                nombre: f.nombre.into(),
                bytes: f.bytes,
                sitios: vec![
                    format!("https://raw.githubusercontent.com/dkaraush/tinyasr/{REVISION}/models/{}.gz", f.nombre),
                    format!("https://huggingface.co/TelegramMessenger/TinyASR/resolve/{REVISION_HF}/models/{}.gz", f.nombre),
                ],
            })
            .collect(),
    )
}

/// **Comprueba lo bajado** (`gz`) y lo deja abierto en `carpeta`. Lo que no
/// cuadra con su sha256 no entra.
#[uniffi::export]
pub fn tinyasr_guardar(gz: String, carpeta: String, nombre: String) -> Result<(), ErrorNucleo> {
    let f = [&VOZ, &OREJA]
        .into_iter()
        .chain(MODELOS.iter().map(|m| &m.f))
        .find(|f| f.nombre == nombre)
        .ok_or_else(|| ErrorNucleo::NoExiste { que: nombre.clone() })?;
    let bytes = std::fs::read(&gz)?;
    let sha: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if bytes.len() as u64 != f.bytes || sha != f.sha {
        return Err(ErrorNucleo::Argumento { detalle: format!("{nombre}: lo bajado no es el fichero de verdad") });
    }
    let dir = PathBuf::from(carpeta);
    std::fs::create_dir_all(&dir)?;
    let parte = dir.join(format!("{nombre}.parte"));
    let r = (|| {
        let mut de = flate2::read::GzDecoder::new(&bytes[..]);
        let mut a = std::io::BufWriter::new(std::fs::File::create(&parte)?);
        let n = std::io::copy(&mut de, &mut a)?;
        std::io::Write::flush(&mut a)?;
        if n != f.abierto {
            return Err(std::io::Error::other(format!("{nombre}: abierto ocupa {n}")));
        }
        std::fs::rename(&parte, dir.join(f.nombre))
    })();
    let _ = std::fs::remove_file(&parte);
    Ok(r?)
}

/// Una palabra oida, en ms desde el principio del audio.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PalabraOida {
    pub desde_ms: i64,
    pub hasta_ms: i64,
    pub texto: String,
    /// Va pegada a la anterior, sin espacio.
    pub pegada: bool,
    /// Lo seguro que estaba quien la oyo, de 0 a 1.
    pub confianza: f64,
}

/// Lo que se dijo: en que idioma (el que mas) y sus palabras.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DichoOido {
    pub idioma: String,
    pub texto: String,
    pub palabras: Vec<PalabraOida>,
}

/// Las palabras en una linea.
#[uniffi::export]
pub fn texto_de_palabras(palabras: Vec<PalabraOida>) -> String {
    juntar(&palabras)
}

fn juntar(p: &[PalabraOida]) -> String {
    let mut s = String::new();
    for x in p {
        if !s.is_empty() && !x.pegada {
            s.push(' ');
        }
        s.push_str(&x.texto);
    }
    s
}

/// El audio de Swift: coma flotante de 32 bits, un canal, 16 kHz.
fn audio(pcm: &[u8]) -> Vec<f32> {
    pcm.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

fn bytes(x: &[f32]) -> Vec<u8> {
    x.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn falla(detalle: impl ToString) -> ErrorNucleo {
    ErrorNucleo::Asistente { detalle: detalle.to_string() }
}

/// **Los modelos abiertos.** Unos 110 MB mientras vive: la app lo suelta al
/// rato de no usarlo.
#[derive(uniffi::Object)]
pub struct OidoTiny {
    voces: Vec<(String, Arc<Voz>)>,
    oreja: Option<Mutex<tinyasr_lid::Model>>,
    /// El idioma de la frase de antes: lo que se supone de una muy corta.
    antes: Mutex<usize>,
}

use voz_tinyasr::lid as tinyasr_lid;

#[uniffi::export]
impl OidoTiny {
    /// Abre lo bajado en `carpeta` para uno o dos idiomas.
    #[uniffi::constructor]
    pub fn abrir(carpeta: String, primero: String, segundo: Option<String>, hilos: u32) -> Result<Arc<Self>, ErrorNucleo> {
        let dir = PathBuf::from(carpeta);
        let p = plan(&primero, segundo.as_deref());
        if p.is_empty() {
            return Err(falla("TinyASR no sabe ese idioma"));
        }
        let vad = dir.join(VOZ.nombre).display().to_string();
        let mut voces: Vec<(String, Arc<Voz>)> = Vec::new();
        let mut abiertos: Vec<(&str, Arc<Voz>)> = Vec::new();
        for (i, m) in &p {
            let v = match abiertos.iter().find(|(n, _)| *n == m.f.nombre) {
                Some((_, v)) => v.clone(),
                None => {
                    let v = Arc::new(Voz::abrir(&dir.join(m.f.nombre).display().to_string(), &vad, hilos.max(1) as usize).map_err(falla)?);
                    abiertos.push((m.f.nombre, v.clone()));
                    v
                }
            };
            voces.push((i.clone(), v));
        }
        let oreja = if voces.len() > 1 {
            let mut o = tinyasr_lid::Model::from_bytes(&std::fs::read(dir.join(OREJA.nombre))?).map_err(falla)?;
            o.set_vad(&std::fs::read(dir.join(VOZ.nombre))?).map_err(falla)?;
            Some(Mutex::new(o))
        } else {
            None
        };
        Ok(Arc::new(OidoTiny { voces, oreja, antes: Mutex::new(0) }))
    }

    /// **Una frase entera a texto**, que empieza en `desde_ms`. Con dos
    /// idiomas, en el que se hable, y mezclados. `vistazo`: aun se esta
    /// diciendo (no cuenta para la siguiente).
    pub fn frase(&self, pcm: Vec<u8>, desde_ms: i64, vistazo: bool) -> Result<DichoOido, ErrorNucleo> {
        let x = audio(&pcm);
        let mut d = self.escribir(&x, desde_ms, HAZ)?;
        // Una palabra suelta («para», «si») se le escapa con silencio alrededor:
        // recortada a lo que suena y por el camino mas directo, otra vez.
        if d.texto.is_empty()
            && let Some((a, b)) = lo_que_suena(&x)
        {
            for margen in [0, HERCIOS / 50] {
                let i = a.saturating_sub(margen);
                d = self.escribir(&x[i..(b + margen).min(x.len())], desde_ms + (i * 1000 / HERCIOS) as i64, 1)?;
                if !d.texto.is_empty() {
                    break;
                }
            }
        }
        if !vistazo
            && !d.texto.is_empty()
            && let Some(k) = self.voces.iter().position(|(i, _)| *i == d.idioma)
        {
            *self.antes.lock().unwrap_or_else(|e| e.into_inner()) = k;
        }
        Ok(d)
    }
}

impl OidoTiny {
    fn escribir(&self, x: &[f32], desde_ms: i64, haz: usize) -> Result<DichoOido, ErrorNucleo> {
        let (k, w) = match &self.oreja {
            None => (0, self.voces[0].1.frase(x, &self.voces[0].0, haz, "").map_err(falla)?),
            Some(o) => {
                let (a, b) = (self.voces[0].0.as_str(), self.voces[1].0.as_str());
                let lid = {
                    let o = o.lock().unwrap_or_else(|e| e.into_inner());
                    o.detect(x, &[a, b]).map(|(l, p)| ((l == b) as usize, p))
                };
                let antes = *self.antes.lock().unwrap_or_else(|e| e.into_inner());
                dos::oir(x.len() as f32 / HERCIOS as f32, lid, antes, |k| self.voces[k].1.frase(x, &self.voces[k].0, haz, "")).map_err(falla)?
            }
        };
        let palabras = de_words(&w, desde_ms);
        Ok(DichoOido { idioma: self.voces[k].0.clone(), texto: juntar(&palabras), palabras })
    }
}

fn de_words(w: &[Word], desde_ms: i64) -> Vec<PalabraOida> {
    w.iter()
        .filter(|w| !w.text.trim().is_empty())
        .map(|w| {
            let ms = |s: f32| (s.max(0.0) * 1000.0).round() as i64 + desde_ms;
            PalabraOida { desde_ms: ms(w.start), hasta_ms: ms(w.end).max(ms(w.start)), texto: w.text.trim().into(), pegada: w.join, confianza: 1.0 }
        })
        .collect()
}

/// Lo que suena en un audio corto, sin el silencio de los lados (Android
/// `loQueSuena`): `None` si no es una palabra o dos.
fn lo_que_suena(x: &[f32]) -> Option<(usize, usize)> {
    let trama = HERCIOS / 50;
    let rms: Vec<f32> = x.chunks_exact(trama).map(|t| (t.iter().map(|v| v * v).sum::<f32>() / trama as f32).sqrt()).collect();
    let suena = rms.iter().copied().fold(0.0, f32::max) / 20.0;
    let a = rms.iter().position(|v| *v > suena)?;
    let b = rms.iter().rposition(|v| *v > suena)?;
    (200..=1200).contains(&((b - a + 1) * 20)).then_some((a * trama, (b + 1) * trama))
}

/// Una frase cerrada y donde empieza.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FraseCortada {
    pub desde_ms: i64,
    pub pcm: Vec<u8>,
}

/// **Del microfono a frases enteras**: Silero dice cuando se habla y la pausa
/// cierra la frase.
#[derive(uniffi::Object)]
pub struct CortadorDeVoz(Mutex<Cortador>);

#[uniffi::export]
impl CortadorDeVoz {
    #[uniffi::constructor]
    pub fn nuevo(carpeta: String, pausa_ms: u32) -> Result<Arc<Self>, ErrorNucleo> {
        let vad = std::fs::read(Path::new(&carpeta).join(VOZ.nombre))?;
        Ok(Arc::new(CortadorDeVoz(Mutex::new(Cortador::nuevo(&vad, pausa_ms.max(100) as usize).map_err(falla)?))))
    }

    /// Mas audio; las frases que acaben con el.
    pub fn dar(&self, pcm: Vec<u8>) -> Vec<FraseCortada> {
        self.con(|c| c.dar(&audio(&pcm)))
    }

    /// Se acabo: lo que quede a medias.
    pub fn acabar(&self) -> Vec<FraseCortada> {
        self.con(|c| c.acabar().into_iter().collect())
    }

    /// La frase que se esta diciendo, para echarle un vistazo.
    pub fn a_medias(&self) -> Option<FraseCortada> {
        self.con(|c| c.a_medias().into_iter().collect()).pop()
    }
}

impl CortadorDeVoz {
    fn con(&self, f: impl FnOnce(&mut Cortador) -> Vec<voz_tinyasr::Frase>) -> Vec<FraseCortada> {
        let mut c = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut c)
            .into_iter()
            .map(|f| FraseCortada { desde_ms: (f.desde * 1000 / HERCIOS as u64) as i64, pcm: bytes(&f.audio) })
            .collect()
    }
}

// ------------------------------------------------- dos idiomas con el de Apple

/// Cada cuanto se decide (ms).
const PASO: i64 = 50;
/// Lo que cuesta cambiar de idioma: una palabra dudosa suelta no lo cambia, un
/// par de palabras claras si.
const CAMBIO: f64 = 1.5;

/// **Dos idiomas con un reconocedor de uno solo**: `a` y `b` son lo que
/// entendio del mismo audio en cada idioma, con lo seguro que estaba de cada
/// palabra. Se queda, trozo a trozo, la version de la que estaba mas seguro: en
/// el idioma que no es, las palabras salen con poca confianza o no salen.
/// (Camino mas probable entre los dos, con un coste por cambiar.)
#[uniffi::export]
pub fn voz_dos_idiomas(a: Vec<PalabraOida>, b: Vec<PalabraOida>) -> Vec<PalabraOida> {
    if a.is_empty() || b.is_empty() {
        return if a.is_empty() { b } else { a };
    }
    let fin = a.iter().chain(&b).map(|p| p.hasta_ms).max().unwrap_or(0);
    let n = (fin / PASO + 1).clamp(1, 2_000_000) as usize;
    let puntos = |v: &[PalabraOida]| {
        let mut p = vec![0.0f64; n];
        for w in v {
            let (i, j) = ((w.desde_ms.max(0) / PASO) as usize, (w.hasta_ms.max(0) / PASO) as usize);
            for x in p.iter_mut().take((j.max(i) + 1).min(n)).skip(i) {
                *x = x.max(w.confianza.clamp(0.0, 1.0));
            }
        }
        p
    };
    let p = [puntos(&a), puntos(&b)];
    // El primero, el de siempre: empieza con una pizca de ventaja.
    let mut mejor = [0.0, -0.1];
    let mut vino: Vec<[u8; 2]> = Vec::with_capacity(n);
    for (x, y) in p[0].iter().zip(&p[1]) {
        let (sigo, cambio) = (mejor, [mejor[1] - CAMBIO, mejor[0] - CAMBIO]);
        let de = [if cambio[0] > sigo[0] { 1 } else { 0 }, if cambio[1] > sigo[1] { 0 } else { 1 }];
        mejor = [sigo[0].max(cambio[0]) + x, sigo[1].max(cambio[1]) + y];
        vino.push(de);
    }
    let mut k = if mejor[1] > mejor[0] { 1u8 } else { 0 };
    let mut quien = vec![0u8; n];
    for t in (0..n).rev() {
        quien[t] = k;
        k = vino[t][k as usize];
    }
    let mut v: Vec<PalabraOida> = Vec::new();
    for (k, lista) in [a, b].into_iter().enumerate() {
        v.extend(lista.into_iter().filter(|w| {
            let medio = ((w.desde_ms + w.hasta_ms).max(0) / 2 / PASO) as usize;
            quien[medio.min(n - 1)] as usize == k
        }));
    }
    v.sort_by_key(|w| w.desde_ms);
    // En el cambio puede asomar dos veces la misma palabra: la mas segura.
    let mut r: Vec<PalabraOida> = Vec::with_capacity(v.len());
    for w in v {
        if let Some(u) = r.last_mut() {
            let pisa = u.hasta_ms.min(w.hasta_ms) - w.desde_ms;
            if pisa * 2 > (w.hasta_ms - w.desde_ms).min(u.hasta_ms - u.desde_ms).max(1) {
                if w.confianza > u.confianza {
                    *u = w;
                }
                continue;
            }
        }
        r.push(w);
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn w(t: &str, a: i64, b: i64, c: f64) -> PalabraOida {
        PalabraOida { desde_ms: a, hasta_ms: b, texto: t.into(), pegada: false, confianza: c }
    }

    #[test]
    fn el_plan_de_cada_par() {
        let nombres = |a: &str, b: Option<&str>| tinyasr_faltan("/no/hay".into(), a.into(), b.map(str::to_string)).map(|v| v.into_iter().map(|f| f.nombre).collect::<Vec<_>>());
        assert_eq!(nombres("es-ES", Some("en-US")).unwrap(), ["silero_vad.onnx", "tinylid.bin", "en-es-it-pt.tzf"]);
        assert_eq!(nombres("es", None).unwrap(), ["silero_vad.onnx", "en-es-it-pt.tzf"]);
        assert_eq!(nombres("es", Some("es-PE")).unwrap().len(), 2, "el mismo no cuenta dos veces");
        assert_eq!(nombres("es", Some("fr")).unwrap().len(), 4, "un modelo de cada uno");
        assert_eq!(nombres("es", Some("klingon")).unwrap().len(), 2, "con el que sabe");
        assert_eq!(nombres("klingon", None), None);
        assert!(tinyasr_idiomas().len() > 60);
    }

    #[test]
    fn lo_que_no_es_el_fichero_no_entra() {
        let d = std::env::temp_dir().join(format!("pindesk-oido-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let gz = d.join("x.gz");
        std::fs::write(&gz, b"no soy un modelo").unwrap();
        let (gz, c) = (gz.display().to_string(), d.join("m").display().to_string());
        assert!(tinyasr_guardar(gz.clone(), c.clone(), "silero_vad.onnx".into()).is_err());
        assert!(tinyasr_guardar(gz, c.clone(), "../../fuera".into()).is_err());
        assert!(!Path::new(&c).join("silero_vad.onnx").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn apple_en_dos_idiomas_se_queda_lo_mas_seguro() {
        // «Abre el contrato and send it to Juan»: cada uno entiende su parte.
        let es = vec![w("Abre", 0, 400, 0.95), w("el", 400, 500, 0.9), w("contrato", 500, 1100, 0.97), w("anse", 1200, 1600, 0.3), w("dito", 1600, 2000, 0.25), w("Juan", 2300, 2700, 0.9)];
        let en = vec![w("Albert", 0, 500, 0.3), w("control", 500, 1100, 0.35), w("and", 1200, 1400, 0.9), w("send", 1400, 1700, 0.95), w("it", 1700, 1850, 0.95), w("to", 1850, 2200, 0.95), w("one", 2300, 2700, 0.4)];
        assert_eq!(juntar(&voz_dos_idiomas(es.clone(), en.clone())), "Abre el contrato and send it to Juan");
        assert_eq!(juntar(&voz_dos_idiomas(en, es)), "Abre el contrato and send it to Juan", "el orden da igual");
    }

    #[test]
    fn una_palabra_dudosa_no_cambia_de_idioma() {
        let es = vec![w("El", 0, 200, 0.9), w("encofrado", 200, 900, 0.7), w("está", 900, 1200, 0.95), w("listo", 1200, 1600, 0.95)];
        let en = vec![w("in", 300, 500, 0.8), w("list", 1200, 1600, 0.5)];
        assert_eq!(juntar(&voz_dos_idiomas(es.clone(), en)), "El encofrado está listo");
        assert_eq!(voz_dos_idiomas(es.clone(), Vec::new()), es);
        assert_eq!(voz_dos_idiomas(Vec::new(), es.clone()), es);
    }

    /// Con voz de verdad: `TINYASR_PRUEBA=<carpeta>` con los modelos abiertos y
    /// `voz/*.f32` (`es-*`, `en-*` y `mezcla-*`).
    #[test]
    fn de_verdad() {
        let Ok(c) = std::env::var("TINYASR_PRUEBA") else { return };
        let o = OidoTiny::abrir(c.clone(), "es".into(), Some("en".into()), 4).unwrap();
        let mut v: Vec<_> = std::fs::read_dir(format!("{c}/voz")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "f32")).collect();
        v.sort();
        for p in v {
            let x = std::fs::read(&p).unwrap();
            let t = std::time::Instant::now();
            let cor = CortadorDeVoz::nuevo(c.clone(), 500).unwrap();
            let mut f: Vec<FraseCortada> = x.chunks(6400).flat_map(|t| cor.dar(t.to_vec())).collect();
            f.extend(cor.acabar());
            let d: Vec<DichoOido> = f.into_iter().map(|f| o.frase(f.pcm, f.desde_ms, false).unwrap()).collect();
            let s = x.len() as f64 / 64_000.0;
            println!("{} ({s:.1} s en {:.2} s)", p.file_name().unwrap().to_string_lossy(), t.elapsed().as_secs_f64());
            for d in &d {
                println!("   [{}] {}", d.idioma, d.texto);
            }
            let n = p.file_name().unwrap().to_string_lossy().to_string();
            assert!(!d.is_empty(), "{n}");
            if let Some(i) = n.split('-').next().filter(|i| *i != "mezcla") {
                assert!(d.iter().all(|d| d.idioma == i || d.texto.is_empty()), "{n}");
            }
        }
    }
}
