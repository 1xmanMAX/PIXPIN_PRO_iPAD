//! **De que idioma es un texto** (Android `d13bb292`,
//! `guardados/IdiomaDelTexto.kt`). En el telefono es Google ML Kit Language
//! ID; en el PC no hay ML Kit, asi que se usa **whatlang** (MIT, Rust puro,
//! trigramas de unos setenta idiomas, sin red ni modelo aparte).
//!
//! **Con umbral**, como en Android: el idioma mas probable vale si su
//! seguridad llega a [`UMBRAL`] (0,5); por debajo, «no se sabe» (`None`), y
//! quien pregunta sigue con lo suyo (las palabras de siempre de
//! [`crate::voz_alta::idioma_del_texto`], el idioma de Ajustes). El umbral se
//! aplica aqui ([`elegir`], puro) para poder probarlo con posibles de mentira.

/// La seguridad minima.
pub const UMBRAL: f64 = 0.5;
/// Menos letras que esto no dicen nada fiable.
pub const MINIMO_DE_LETRAS: usize = 12;
/// Lo que se mira como mucho: con un parrafo basta.
pub const TOPE_DE_LETRAS: usize = 2_000;

/// **El idioma, si se sabe** (puro): el mas seguro de `posibles` (codigo de
/// tres letras de ISO 639-3, o ya de dos) si llega a `umbral`, en su codigo
/// corto («spa» → «es»). `None` si no llega nadie o no se conoce.
pub fn elegir(posibles: &[(&str, f64)], umbral: f64) -> Option<String> {
    let (codigo, seguridad) = posibles
        .iter()
        .filter(|(c, _)| !c.trim().is_empty())
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if *seguridad < umbral {
        return None;
    }
    corto(codigo)
}

/// El codigo corto de una lengua («spa» → «es», «cmn» → «zh», «es» → «es»).
pub fn corto(codigo: &str) -> Option<String> {
    let c = codigo.trim().to_lowercase();
    let c = c.split(['-', '_']).next().unwrap_or_default();
    if c.len() == 2 && c.chars().all(|x| x.is_ascii_alphabetic()) {
        return Some(c.to_string());
    }
    let dos = match c {
        "spa" => "es",
        "eng" => "en",
        "por" => "pt",
        "fra" => "fr",
        "ita" => "it",
        "deu" => "de",
        "rus" => "ru",
        "jpn" => "ja",
        "kor" => "ko",
        "cmn" | "zho" => "zh",
        "ara" | "arb" => "ar",
        "hin" => "hi",
        "ind" => "id",
        "tur" => "tr",
        "nld" => "nl",
        "pol" => "pl",
        "ukr" => "uk",
        "cat" => "ca",
        "ces" => "cs",
        "swe" => "sv",
        "dan" => "da",
        "fin" => "fi",
        "nob" => "nb",
        "ell" => "el",
        "heb" => "he",
        "ron" => "ro",
        "hun" => "hu",
        "vie" => "vi",
        "tha" => "th",
        "ben" => "bn",
        "urd" => "ur",
        "pes" | "fas" => "fa",
        "msa" | "zsm" => "ms",
        "bul" => "bg",
        "hrv" => "hr",
        "srp" => "sr",
        "slk" => "sk",
        "slv" => "sl",
        "lit" => "lt",
        "lav" => "lv",
        "est" => "et",
        "epo" => "eo",
        "tgl" => "tl",
        "afr" => "af",
        _ => return None,
    };
    Some(dos.to_string())
}

/// Los idiomas que se miran: los catorce de la app y unos cuantos vecinos
/// que se confunden con ellos (catalan, neerlandes, polaco, ucraniano). Con
/// todos los de whatlang, un texto ruso se reparte entre las lenguas
/// cirilicas y no llega al umbral nunca.
fn detector() -> &'static whatlang::Detector {
    use whatlang::Lang::*;
    static D: std::sync::OnceLock<whatlang::Detector> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        whatlang::Detector::with_allowlist(vec![
            Spa, Eng, Por, Fra, Ita, Deu, Rus, Jpn, Kor, Cmn, Ara, Hin, Ind, Tur, Cat, Nld, Pol,
            Ukr,
        ])
    })
}

/// **De que idioma es `texto`**: su codigo («es», «en», «ja»…), o `None` si
/// es corto o no se sabe con seguridad.
pub fn identificar(texto: &str) -> Option<String> {
    let t: String = texto.trim().chars().take(TOPE_DE_LETRAS).collect();
    if t.chars().filter(|c| c.is_alphabetic()).count() < MINIMO_DE_LETRAS {
        return None;
    }
    let info = detector().detect(&t)?;
    elegir(&[(info.lang().code(), info.confidence())], UMBRAL)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_umbral_se_aplica_aqui() {
        assert_eq!(
            elegir(&[("spa", 0.9), ("por", 0.4)], UMBRAL).as_deref(),
            Some("es")
        );
        assert_eq!(elegir(&[("spa", 0.3)], UMBRAL), None);
        assert_eq!(elegir(&[], UMBRAL), None);
        assert_eq!(elegir(&[("", 0.99)], UMBRAL), None);
        assert_eq!(
            elegir(&[("xyz", 0.99)], UMBRAL),
            None,
            "lo que no se conoce"
        );
        assert_eq!(elegir(&[("zh-Latn", 0.8)], UMBRAL).as_deref(), Some("zh"));
        assert_eq!(corto("cmn").as_deref(), Some("zh"));
        assert_eq!(corto("PT").as_deref(), Some("pt"));
    }

    #[test]
    fn sabe_los_idiomas_de_la_app() {
        for (texto, idioma) in [
            (
                "El contrato fija la entrega para el quince de marzo y una penalización por cada semana de retraso.",
                "es",
            ),
            (
                "The contract sets the delivery for the fifteenth of March and a penalty for every week of delay.",
                "en",
            ),
            (
                "O contrato fixa a entrega para o dia quinze de março e uma multa por cada semana de atraso.",
                "pt",
            ),
            (
                "Le contrat fixe la livraison au quinze mars et une pénalité pour chaque semaine de retard.",
                "fr",
            ),
            (
                "Der Vertrag legt die Lieferung auf den fünfzehnten März und eine Strafe für jede Woche Verzug fest.",
                "de",
            ),
            (
                "Договор устанавливает поставку на пятнадцатое марта и штраф за каждую неделю задержки.",
                "ru",
            ),
            (
                "契約では納品日を三月十五日とし、遅延した週ごとに違約金を定めています。",
                "ja",
            ),
        ] {
            assert_eq!(identificar(texto).as_deref(), Some(idioma), "{texto}");
        }
        // Corto: no se sabe.
        assert_eq!(identificar("hola"), None);
        assert_eq!(identificar("   "), None);
    }
}
