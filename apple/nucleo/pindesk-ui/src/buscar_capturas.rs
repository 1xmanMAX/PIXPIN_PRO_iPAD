//! **Buscar en las capturas** (6-dic-2026). El usuario: «cuando tomo
//! capturas todo se agrupa dentro de un grupo; este grupo me permite buscar
//! el texto debido a que tenemos OCR. Que haya una funcion que me permita
//! buscar mas rapido».
//!
//! Lo que decide la galeria al buscar, sin ventana para poder probarlo:
//!
//! - **Cada captura tiene su [`Ficha`]**, hecha UNA vez (al listarla o al
//!   llegar su texto): las palabras de su nombre, de su fecha y del texto que
//!   leyo el OCR, ya sin tildes ni mayusculas y sin repetir. Buscar no vuelve
//!   a plegar miles de lineas en cada tecla.
//! - **Cada palabra buscada tiene que casar** con alguna de la ficha
//!   («obra acero» afina, no ensancha), y casa de mejor a peor: igual, por su
//!   principio («presu» → «presupuesto»), por dentro, **con las confusiones
//!   del OCR** (`0`/`o`, `1`/`l`/`i`, `5`/`s`, `rn`/`m`…: «rniraflores» es
//!   «miraflores») y, en palabras de cuatro letras o mas y sin cifras, **con
//!   una errata** (dos en las de ocho o mas), con [`distancia`] del buscador
//!   de ajustes.
//! - **Las que mas casan, arriba** ([`resultados`]); a igualdad, la mas
//!   nueva primero, que es como llega la lista.
//! - **El trozo de texto** con lo encontrado resaltado ([`fragmento`]), para
//!   ver en la miniatura POR QUE salio.

use std::ops::Range;

use crate::buscador_ajustes::{distancia, normal, separa};

// ---------------------------------------------------------------- palabras

/// Una palabra ya plegada, y su forma sin las confusiones del OCR.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Palabra {
    plegada: String,
    letras: usize,
    sin_confusion: String,
}

impl Palabra {
    fn de(plegada: String) -> Palabra {
        Palabra {
            letras: plegada.chars().count(),
            sin_confusion: sin_confusiones(&plegada),
            plegada,
        }
    }
}

/// **Lo que el OCR confunde**, llevado a una sola forma: `0` y `o`; `1`,
/// `i`, `l`, `|` y `!`; `5` y `s`; `8` y `b`; `2` y `z`; `rn` y `m`; `vv`
/// y `w`. Solo se usa para comparar, nunca se ensena.
fn sin_confusiones(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        match (cs[i], cs.get(i + 1).copied()) {
            ('r', Some('n')) => {
                out.push('m');
                i += 2;
                continue;
            }
            ('v', Some('v')) => {
                out.push('w');
                i += 2;
                continue;
            }
            _ => {}
        }
        out.push(match cs[i] {
            '0' => 'o',
            '1' | 'i' | '|' | '!' => 'l',
            '5' => 's',
            '8' => 'b',
            '2' => 'z',
            c => c,
        });
        i += 1;
    }
    out
}

/// Las palabras de un texto, plegadas y sin repetir (en el orden en que
/// salen la primera vez).
fn palabras_unicas(texto: &str) -> Vec<Palabra> {
    let mut vistas = std::collections::HashSet::new();
    normal(texto)
        .split(separa)
        .filter(|p| !p.is_empty() && vistas.insert(p.to_string()))
        .map(|p| Palabra::de(p.to_string()))
        .collect()
}

/// Los puntos de cada forma de casar.
pub const IGUAL: u32 = 100;
pub const PRINCIPIO: u32 = 80;
pub const DENTRO: u32 = 60;
pub const CONFUSION_OCR: u32 = 45;
pub const ERRATA: u32 = 30;

/// Lo bien que casa una palabra buscada con una de la captura, sin
/// erratas ni confusiones (0 = no casa).
fn casar_claro(q: &Palabra, t: &Palabra) -> u32 {
    if t.plegada == q.plegada {
        IGUAL
    } else if t.plegada.starts_with(&q.plegada) {
        PRINCIPIO
    } else if q.letras >= 2 && t.plegada.contains(&q.plegada) {
        DENTRO
    } else {
        0
    }
}

/// Lo mismo, con lo que el OCR lee mal y con erratas: solo palabras de
/// cuatro letras o mas (en las cortas, una letra cambiada es otra palabra).
fn casar_difuso(q: &Palabra, t: &Palabra) -> u32 {
    if q.letras < 4 || t.letras + 2 < q.letras {
        return 0;
    }
    if t.sin_confusion == q.sin_confusion || t.sin_confusion.starts_with(&q.sin_confusion) {
        return CONFUSION_OCR;
    }
    // Con cifras no hay erratas: «0001» y «0003», o dos importes, son
    // cosas distintas (la confusion `0`/`o` de arriba si vale).
    if q.plegada.chars().any(|c| c.is_ascii_digit()) {
        return 0;
    }
    let tope = if q.letras >= 8 { 2 } else { 1 };
    let d = distancia(&q.sin_confusion, &t.sin_confusion, tope);
    if d <= tope {
        return ERRATA - 10 * (d as u32).saturating_sub(1);
    }
    // A medio escribir: el principio de la palabra, con una errata.
    if q.letras >= 5 && t.letras > q.letras {
        let principio: String = t.sin_confusion.chars().take(q.letras).collect();
        if distancia(&q.sin_confusion, &principio, 1) <= 1 {
            return ERRATA - 10;
        }
    }
    0
}

fn casar(q: &Palabra, t: &Palabra) -> u32 {
    match casar_claro(q, t) {
        0 => casar_difuso(q, t),
        n => n,
    }
}

// ------------------------------------------------------------------ fichas

/// **Lo que se busca de una captura**, preparado una vez.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ficha {
    /// Las del nombre y la fecha.
    nombre: Vec<Palabra>,
    /// Las del texto leido.
    texto: Vec<Palabra>,
}

impl Ficha {
    /// `nombre` es el del fichero, `fecha` lo que se quiera encontrar de su
    /// dia («3 dic viernes 03/12/2026») y `texto` lo leido, si ya se leyo.
    pub fn nueva(nombre: &str, fecha: &str, texto: Option<&str>) -> Ficha {
        let texto = texto.unwrap_or("");
        Ficha {
            nombre: palabras_unicas(&format!("{nombre} {fecha}")),
            texto: palabras_unicas(texto),
        }
    }
}

/// Lo buscado, ya en palabras.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Consulta {
    palabras: Vec<Palabra>,
}

impl Consulta {
    pub fn nueva(texto: &str) -> Consulta {
        Consulta {
            palabras: palabras_unicas(texto),
        }
    }

    pub fn vacia(&self) -> bool {
        self.palabras.is_empty()
    }
}

/// **Los puntos de una captura** para lo buscado: la suma de lo mejor que
/// casa cada palabra, o `None` si alguna no casa con nada. Lo claro se mira
/// antes en todas las palabras de la ficha; lo difuso (que es lo caro) solo
/// si no hubo nada claro.
pub fn puntuar(c: &Consulta, f: &Ficha) -> Option<u32> {
    let mut total = 0;
    for q in &c.palabras {
        let todas = || f.nombre.iter().chain(f.texto.iter());
        let mut mejor = 0;
        for t in todas() {
            mejor = mejor.max(casar_claro(q, t));
            if mejor == IGUAL {
                break;
            }
        }
        if mejor == 0 {
            for t in todas() {
                mejor = mejor.max(casar_difuso(q, t));
                if mejor == CONFUSION_OCR {
                    break;
                }
            }
        }
        if mejor == 0 {
            return None;
        }
        total += mejor;
    }
    Some(total)
}

/// **Lo que sale**, en posiciones de `fichas`: las que casan con lo
/// buscado, de mas puntos a menos y, a igualdad, en el orden en que venian
/// (la lista va de la mas nueva a la mas vieja). Sin nada buscado, todas,
/// en su orden.
pub fn resultados<'a>(c: &Consulta, fichas: impl IntoIterator<Item = &'a Ficha>) -> Vec<usize> {
    let mut v: Vec<(usize, u32)> = fichas
        .into_iter()
        .enumerate()
        .filter_map(|(i, f)| puntuar(c, f).map(|p| (i, p)))
        .collect();
    // Estable: a igualdad de puntos, como venian.
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v.into_iter().map(|(i, _)| i).collect()
}

// --------------------------------------------------------------- fragmento

/// Un trozo del texto leido, con lo que caso resaltado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragmento {
    /// En una linea, con «…» si se corto por algun lado.
    pub texto: String,
    /// Lo que se resalta, en bytes de `texto`.
    pub resaltes: Vec<Range<usize>>,
}

/// **El trozo de `original` que explica el resultado**: unas `largo`
/// letras alrededor de la primera palabra que casa, con todas las que casan
/// dentro resaltadas. `None` si lo buscado no esta en el texto (salio por
/// el nombre o la fecha) o no hay nada buscado.
pub fn fragmento(original: &str, c: &Consulta, largo: usize) -> Option<Fragmento> {
    if c.vacia() {
        return None;
    }
    // En una linea: los saltos y los espacios de mas, uno.
    let linea = original.split_whitespace().collect::<Vec<_>>().join(" ");
    // Las palabras con su sitio (en bytes de `linea`).
    let mut casan: Vec<Range<usize>> = Vec::new();
    let mut desde: Option<usize> = None;
    let mut mirar = |r: Range<usize>| {
        let p = Palabra::de(normal(&linea[r.clone()]));
        if c.palabras.iter().any(|q| casar(q, &p) > 0) {
            casan.push(r);
        }
    };
    for (b, ch) in linea.char_indices() {
        if separa(ch) {
            if let Some(d) = desde.take() {
                mirar(d..b);
            }
        } else if desde.is_none() {
            desde = Some(b);
        }
    }
    if let Some(d) = desde {
        mirar(d..linea.len());
    }
    let primera = casan.first()?.clone();

    // La ventana, en letras: lo encontrado a un tercio del principio.
    let letras: Vec<usize> = linea.char_indices().map(|(b, _)| b).collect();
    let n = letras.len();
    let en_letra = |b: usize| letras.partition_point(|&x| x < b);
    let i0 = en_letra(primera.start);
    let mut ini = i0.saturating_sub(largo / 3);
    // Sin cortar una palabra por delante, si cabe.
    if ini > 0
        && let Some(k) = (ini..i0).find(|&k| linea[letras[k]..].starts_with(' '))
    {
        ini = k + 1;
    }
    let fin = (ini + largo).min(n);
    let (b0, b1) = (
        letras[ini],
        if fin == n { linea.len() } else { letras[fin] },
    );
    let delante = if ini > 0 { "…" } else { "" };
    let detras = if fin < n { "…" } else { "" };
    let texto = format!("{delante}{}{detras}", &linea[b0..b1]);
    let mover = delante.len();
    let resaltes = casan
        .into_iter()
        .filter(|r| r.start < b1 && r.end > b0)
        .map(|r| (r.start.max(b0) - b0 + mover)..(r.end.min(b1) - b0 + mover))
        .collect();
    Some(Fragmento { texto, resaltes })
}

// ------------------------------------------------------------------- fechas

/// La fecha civil de un dia desde 1970 (Howard Hinnant, `civil_from_days`).
pub fn fecha_civil(dia: i64) -> (i64, u32, u32) {
    let z = dia + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Las fechas en cifras que se pueden escribir para encontrar las capturas
/// de un dia: «03/12/2026», «3/12» y «2026-12-03».
pub fn fecha_en_cifras(dia: i64) -> String {
    let (a, m, d) = fecha_civil(dia);
    format!("{d:02}/{m:02}/{a} {d}/{m} {a}-{m:02}-{d:02}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El 2-dic-2026 fue miercoles: 20 789 dias desde 1970.
    const MIERCOLES: i64 = 20_789;

    fn ficha(nombre: &str, texto: Option<&str>) -> Ficha {
        Ficha::nueva(nombre, "", texto)
    }

    #[test]
    fn la_fecha_civil() {
        assert_eq!(fecha_civil(MIERCOLES), (2026, 12, 2));
        assert_eq!(fecha_civil(0), (1970, 1, 1));
        let cifras = fecha_en_cifras(MIERCOLES);
        assert!(cifras.contains("02/12/2026") && cifras.contains("2026-12-02"));
    }

    #[test]
    fn sin_tildes_ni_mayusculas_y_todas_las_palabras() {
        let f = ficha(
            "captura-20261202-101500.png",
            Some("Presupuesto Obra MIRAFLORES · Acero corrugado"),
        );
        assert!(puntuar(&Consulta::nueva("miraflóres"), &f).is_some());
        assert!(puntuar(&Consulta::nueva("ACERO obra"), &f).is_some());
        assert!(
            puntuar(&Consulta::nueva("101500"), &f).is_some(),
            "por el nombre"
        );
        assert_eq!(puntuar(&Consulta::nueva(""), &f), Some(0), "sin nada, todo");
        // Caso negativo: una palabra que no esta basta para que no salga.
        assert_eq!(puntuar(&Consulta::nueva("acero ladrillo"), &f), None);
    }

    #[test]
    fn tolera_lo_que_el_ocr_lee_mal_y_las_erratas() {
        // Lo que leyo el OCR, con sus fallos tipicos.
        let f = ficha("c.png", Some("Presupuest0 rniraflores 5ector B1oque"));
        for buscado in ["presupuesto", "miraflores", "sector", "bloque"] {
            assert!(
                puntuar(&Consulta::nueva(buscado), &f).is_some(),
                "{buscado} tendria que encontrarse"
            );
        }
        // Y lo que escribe mal el usuario: una letra bailada o de menos.
        let g = ficha("c.png", Some("Cronograma de la estructura"));
        assert!(puntuar(&Consulta::nueva("cronogarma"), &g).is_some());
        assert!(puntuar(&Consulta::nueva("estrutura"), &g).is_some());
        assert!(
            puntuar(&Consulta::nueva("cronogr"), &g).is_some(),
            "a medias"
        );
        // Casos negativos: las palabras cortas no se adivinan, y en una de
        // cuatro letras dos cambiadas ya son otra palabra.
        assert_eq!(puntuar(&Consulta::nueva("lz"), &g), None);
        assert_eq!(puntuar(&Consulta::nueva("crono xyzw"), &g), None);
        assert_eq!(puntuar(&Consulta::nueva("esto"), &g), None);
        // Ni con cifras: otro numero es otra cosa, aunque se parezca.
        let h = ficha("captura-0003.png", Some("Factura 1250 €"));
        assert_eq!(puntuar(&Consulta::nueva("0001"), &h), None);
        assert_eq!(puntuar(&Consulta::nueva("1260"), &h), None);
        assert!(
            puntuar(&Consulta::nueva("125o"), &h).is_some(),
            "la o por el 0, si"
        );
    }

    #[test]
    fn lo_que_mejor_casa_va_arriba_y_a_igualdad_la_mas_nueva() {
        // En el orden de la lista: la mas nueva primero.
        let fichas = [
            ficha("a.png", Some("plano de la obra con errores")),
            ficha("b.png", Some("Presupuest0 general")),
            ficha("c.png", Some("presupuesto final")),
            ficha("d.png", Some("presupuesto anterior")),
            ficha("e.png", Some("nada que ver")),
        ];
        let c = Consulta::nueva("presupuesto");
        let r = resultados(&c, &fichas);
        // Las dos exactas, en su orden; despues la que leyo mal el OCR.
        assert_eq!(r, vec![2, 3, 1]);
        // Por el principio casan las tres igual (lo leido mal tambien empieza
        // asi): en el orden de la lista.
        let r = resultados(&Consulta::nueva("presu"), &fichas);
        assert_eq!(r, vec![1, 2, 3]);
        // Sin nada buscado, todas en su orden.
        let todas = resultados(&Consulta::default(), &fichas);
        assert_eq!(todas, vec![0, 1, 2, 3, 4]);
        // Caso negativo: lo que no esta en ninguna, nada.
        assert!(resultados(&Consulta::nueva("ladrillo"), &fichas).is_empty());
    }

    #[test]
    fn el_fragmento_ensena_lo_encontrado_resaltado() {
        let texto = "Informe semanal\n\nLa partida de acero corrugado sube un 12 % en la obra de Miraflores, segun el proveedor.";
        let c = Consulta::nueva("miraflores acero");
        let f = fragmento(texto, &c, 40).expect("esta en el texto");
        assert!(!f.texto.contains('\n'), "en una linea");
        let resaltado: Vec<&str> = f.resaltes.iter().map(|r| &f.texto[r.clone()]).collect();
        assert!(
            resaltado.contains(&"acero"),
            "{resaltado:?} en «{}»",
            f.texto
        );
        assert!(f.texto.starts_with('…') && f.texto.ends_with('…'));
        // Las tildes y el OCR: lo resaltado es lo que pone, no lo buscado.
        let f = fragmento("Plano de cimentaci0n", &Consulta::nueva("cimentación"), 80).unwrap();
        assert_eq!(&f.texto[f.resaltes[0].clone()], "cimentaci0n");
        assert!(!f.texto.contains('…'), "cabe entero: sin puntos");
        // Casos negativos: salio por el nombre (no esta en el texto), o no
        // hay nada buscado.
        assert!(fragmento(texto, &Consulta::nueva("ladrillo"), 40).is_none());
        assert!(fragmento(texto, &Consulta::default(), 40).is_none());
    }

    #[test]
    fn el_fragmento_no_corta_letras_de_varios_bytes() {
        let texto = "ñandú ".repeat(30) + "camión grúa " + &"pingüino ".repeat(30);
        let f = fragmento(&texto, &Consulta::nueva("grua"), 30).unwrap();
        let r = f.resaltes[0].clone();
        assert_eq!(&f.texto[r], "grúa");
    }
}
