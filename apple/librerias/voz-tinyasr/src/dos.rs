//! **Dos idiomas a la vez**, también dentro de la misma frase («abre el chat *and then send it to Juan*»).
//!
//! TinyASR oye en un solo idioma y lo que se dice en otro **no lo escribe** (medido con FLEURS: una frase inglesa con
//! `es` sale vacía casi siempre). De eso sale la regla:
//!
//! 1. `tinylid` dice qué idioma domina. Si está seguro y la frase queda escrita sin huecos, ya está: una sola pasada.
//! 2. Si duda, o quedan huecos, se oye también en el otro. Manda el que más escribió (parecidos: el que dice `tinylid`; y
//!    si ni él lo sabe, el de la frase de antes).
//! 3. En los huecos del que manda van las palabras del otro, por su tiempo.

use tinyasr::Word;

/// Desde aquí `tinylid` no falla (en 1.200 trozos de 0,7 a 30 s, ninguno mal con 0,8 o más).
pub const SEGURO: f32 = 0.8;
const DUDA: f32 = 0.6;
/// Un hueco (s) donde caben palabras del otro idioma.
const HUECO: f32 = 0.45;
/// Lo que puede pisar una palabra a la de al lado.
const PISAR: f32 = 0.12;

/// Los tramos sin palabras de `0..fin` de al menos [`HUECO`].
fn huecos(w: &[Word], fin: f32) -> Vec<(f32, f32)> {
    let mut v = Vec::new();
    let mut desde = 0.0;
    for x in w {
        if x.start - desde >= HUECO {
            v.push((desde, x.start));
        }
        desde = x.end.max(desde);
    }
    if fin - desde >= HUECO {
        v.push((desde, fin));
    }
    v
}

fn letras(w: &[Word]) -> usize {
    w.iter().map(|x| x.text.chars().filter(|c| c.is_alphanumeric()).count()).sum()
}

/// `oir(k)`: la frase en el idioma `k` (0 o 1), que dura `dura` s. `lid`: cuál domina y con qué seguridad. `antes`: el de la
/// frase anterior. Devuelve el que manda y las palabras.
pub fn oir(dura: f32, lid: Option<(usize, f32)>, antes: usize, mut oir: impl FnMut(usize) -> Result<Vec<Word>, String>) -> Result<(usize, Vec<Word>), String> {
    // Los bordes no cuentan como hueco: la frase lleva un poco de silencio antes y después.
    let sin_bordes = |w: &[Word]| huecos(w, dura).into_iter().filter(|(a, b)| b - a >= if *a == 0.0 || *b >= dura { 0.75 } else { HUECO }).count();
    let (primero, p) = lid.unwrap_or((antes, 0.0));
    let a = oir(primero)?;
    if p >= SEGURO && !a.is_empty() && sin_bordes(&a) == 0 {
        return Ok((primero, a));
    }
    let b = oir(1 - primero)?;
    let (la, lb) = (letras(&a), letras(&b));
    // Parecidos (el otro idioma también «entendió»): quien diga tinylid; si duda, el de antes.
    let gana_b = if p >= SEGURO {
        lb > la * 2
    } else if la.min(lb) * 10 >= la.max(lb) * 7 {
        p < DUDA && antes != primero
    } else {
        lb > la
    };
    let (k, manda, otro) = if gana_b { (1 - primero, b, a) } else { (primero, a, b) };
    Ok((k, rellenar(manda, otro, dura)))
}

/// Lo de `otro` que cae en los huecos de `manda`, en su sitio. Una palabra suelta y corta no basta: suele ser ruido.
fn rellenar(manda: Vec<Word>, otro: Vec<Word>, dura: f32) -> Vec<Word> {
    if manda.is_empty() || otro.is_empty() {
        return if manda.is_empty() { otro } else { manda };
    }
    let mut v = Vec::new();
    for (a, b) in huecos(&manda, dura) {
        let caben: Vec<Word> = otro.iter().filter(|w| w.start >= a - PISAR && w.end <= b + PISAR).cloned().collect();
        if letras(&caben) >= 5 {
            v.extend(caben);
        }
    }
    if v.is_empty() {
        return manda;
    }
    v.extend(manda);
    v.sort_by(|x, y| x.start.total_cmp(&y.start));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(t: &str, a: f32, b: f32) -> Word {
        Word { text: t.into(), start: a, end: b, join: false }
    }
    fn junta(v: &[Word]) -> String {
        v.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ")
    }
    fn con(lid: Option<(usize, f32)>, antes: usize, es: Vec<Word>, en: Vec<Word>, dura: f32) -> (usize, String, usize) {
        let mut veces = 0;
        let (k, v) = oir(dura, lid, antes, |k| { veces += 1; Ok(if k == 0 { es.clone() } else { en.clone() }) }).unwrap();
        (k, junta(&v), veces)
    }

    #[test]
    fn seguro_y_sin_huecos_una_sola_pasada() {
        assert_eq!(con(Some((0, 0.95)), 1, vec![w("Abre", 0.3, 0.6), w("el", 0.6, 0.7), w("plano.", 0.7, 1.2)], vec![w("Oh", 0.3, 0.6)], 1.5), (0, "Abre el plano.".into(), 1));
    }

    #[test]
    fn mezclada_se_rellenan_los_huecos() {
        let es = vec![w("Abre", 0.2, 0.5), w("el", 0.5, 0.6), w("chat", 0.6, 1.0)];
        let en = vec![w("Abra", 0.2, 0.5), w("and", 1.1, 1.3), w("send", 1.3, 1.6), w("it.", 1.6, 1.9)];
        assert_eq!(con(Some((0, 0.9)), 0, es, en, 2.1), (0, "Abre el chat and send it.".into(), 2));
    }

    #[test]
    fn si_duda_manda_el_que_escribio_y_empatados_el_de_antes() {
        assert_eq!(con(Some((0, 0.55)), 0, vec![], vec![w("Open", 0.1, 0.4), w("it.", 0.4, 0.6)], 0.8).0, 1);
        let (es, en) = (vec![w("No.", 0.1, 0.4)], vec![w("No.", 0.1, 0.4)]);
        assert_eq!(con(Some((1, 0.55)), 0, es.clone(), en.clone(), 0.6).0, 0);
        assert_eq!(con(Some((1, 0.7)), 0, es, en, 0.6).0, 1);
        assert_eq!(con(None, 0, vec![], vec![], 0.6), (0, String::new(), 2));
    }

    #[test]
    fn una_silaba_de_ruido_no_se_mete() {
        let es = vec![w("Hola", 0.1, 0.4), w("Juan.", 1.4, 1.8)];
        assert_eq!(con(Some((0, 0.9)), 0, es, vec![w("uh", 0.7, 0.9)], 1.9).1, "Hola Juan.");
    }
}
