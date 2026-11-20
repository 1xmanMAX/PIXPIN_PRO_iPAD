//! **Encontrar en el documento lo que el usuario nombra, sin verlo**
//! (Android `1ed2e144`, `Localizar`, 15-nov-2026, el dueño: «con DeepSeek el
//! agente no puede ver la pantalla: le digo "subraya el título" y no
//! encuentra el título. Dale herramientas para localizar con precisión, no
//! hace falta que sean capturas»).
//!
//! El visor da sus **renglones** ([`Pieza`]): el texto, la pagina, la caja
//! en fracciones de la pagina (`[x, y, ancho, alto]`, de 0 a 1, hacia
//! abajo) y lo que se sepa de su letra (tamaño, negrita). Salen de la capa
//! de texto del PDF o, si no la tiene, del OCR de la hoja. Aqui lo puro:
//! buscar por texto (sin mirar tildes ni mayusculas, la caja estrechada al
//! trozo) o por papel ([`Papel`]: el titulo, los encabezados, el parrafo N,
//! la fecha, la firma), y decir cada hallazgo con su id y su zona, que es lo
//! que pide `anotar_documento` para subrayar, resaltar o encerrar.

use crate::fechas::normalizar;

/// Un renglon de una pagina.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pieza {
    pub texto: String,
    /// Desde 1.
    pub pagina: u32,
    /// `[x, y, ancho, alto]` en fracciones de la pagina.
    pub caja: [f32; 4],
    /// El tamaño de su letra (en puntos, o el alto de la caja si no se sabe).
    pub tam: f32,
    pub negrita: bool,
    /// **La caja de la tinta de cada letra** de `texto` (`[x0, y0, x1, y1]`
    /// en fracciones; `None` en los blancos que se anaden entre palabras), si
    /// sale de la capa de texto. Con ella lo localizado se estrecha a las
    /// letras de verdad (Android `6cc48f2f`, «lo que el agente resalta cae en
    /// la tinta»); sin ella (el OCR), a prorrata del renglon.
    pub letras: Vec<Option<[f32; 4]>>,
}

/// **Los renglones de una hoja de la capa de texto** (las letras con su
/// caja, en fracciones, como `PaginaDeTexto`): las seguidas del mismo
/// renglon juntas, con la caja que cubre su tinta y la de cada letra.
pub fn renglones_de_letras(texto: &str, cajas: &[Option<[f32; 4]>], pagina: u32) -> Vec<Pieza> {
    let mut v: Vec<Pieza> = Vec::new();
    let mut letras: Vec<(char, Option<[f32; 4]>)> = Vec::new();
    let mut caja: Option<[f32; 4]> = None;
    let cerrar = |letras: &mut Vec<(char, Option<[f32; 4]>)>,
                  caja: &mut Option<[f32; 4]>,
                  v: &mut Vec<Pieza>| {
        let c = caja.take();
        let desde = letras.iter().position(|(l, _)| !l.is_whitespace());
        let hasta = letras.iter().rposition(|(l, _)| !l.is_whitespace());
        if let (Some(c), Some(a), Some(b)) = (c, desde, hasta) {
            let trozo = &letras[a..=b];
            v.push(Pieza {
                texto: trozo.iter().map(|(l, _)| *l).collect(),
                pagina,
                caja: [c[0], c[1], c[2] - c[0], c[3] - c[1]],
                tam: (c[3] - c[1]) * 1000.0,
                negrita: false,
                letras: trozo.iter().map(|(_, k)| *k).collect(),
            });
        }
        letras.clear();
    };
    for (letra, c) in texto.chars().zip(cajas.iter()) {
        match c {
            None if letra == '\n' => cerrar(&mut letras, &mut caja, &mut v),
            None => letras.push((letra, None)),
            Some(c) => {
                if let Some(u) = caja {
                    let alto = (u[3] - u[1]).max(c[3] - c[1]);
                    let mismo = (c[1] - u[1]).abs() < alto * 0.5 && c[0] >= u[0] - alto;
                    if !mismo {
                        cerrar(&mut letras, &mut caja, &mut v);
                    }
                }
                letras.push((letra, Some(*c)));
                caja = Some(match caja {
                    Some(u) => [
                        u[0].min(c[0]),
                        u[1].min(c[1]),
                        u[2].max(c[2]),
                        u[3].max(c[3]),
                    ],
                    None => *c,
                });
            }
        }
    }
    cerrar(&mut letras, &mut caja, &mut v);
    v
}

/// Lo que se puede pedir por su papel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Papel {
    Texto,
    Titulo,
    Encabezados,
    Parrafo(usize),
    Fecha,
    Firma,
}

impl Papel {
    /// El papel dicho («título», «encabezados», «párrafo», «fecha»,
    /// «firma»), con el numero del parrafo si se da.
    pub fn de(t: &str, n: Option<usize>) -> Option<Papel> {
        let w = normalizar(t.trim());
        let w = w.trim_end_matches('s');
        Some(match w {
            "texto" | "frase" | "palabra" | "text" => Papel::Texto,
            "titulo" | "title" | "titular" => Papel::Titulo,
            "encabezado" | "subtitulo" | "seccione" | "seccion" | "heading" => Papel::Encabezados,
            "parrafo" | "paragraph" => Papel::Parrafo(n.unwrap_or(1).max(1)),
            "fecha" | "date" => Papel::Fecha,
            "firma" | "signature" => Papel::Firma,
            _ => return None,
        })
    }
}

/// Un hallazgo: su id (`L1`…), la pieza (con la caja estrechada a lo
/// buscado) y por que.
#[derive(Debug, Clone, PartialEq)]
pub struct Hallado {
    pub id: String,
    pub pieza: Pieza,
    pub porque: String,
}

/// Cada letra sin tilde y en minuscula, y lo que no es letra ni cifra un
/// espacio, con el mismo numero de letras que el original (para estrechar
/// la caja a un trozo).
fn plegar(s: &str) -> Vec<char> {
    s.chars()
        .map(|c| {
            let b = normalizar(&c.to_string()).chars().next().unwrap_or(c);
            if b.is_alphanumeric() { b } else { ' ' }
        })
        .collect()
}

/// Donde esta `q` (plegada) dentro de `t` (plegado), por letras.
fn posicion(t: &[char], q: &[char]) -> Option<usize> {
    if q.is_empty() || q.len() > t.len() {
        return None;
    }
    (0..=t.len() - q.len()).find(|&i| t[i..i + q.len()] == *q)
}

/// **La caja de las letras `desde..hasta`** de un renglon de `n` letras:
/// la que cubre la tinta de esas letras si la pieza trae la de cada una (la
/// capa de texto); si no (el OCR), a partes iguales.
fn estrechar(p: &Pieza, desde: usize, hasta: usize, n: usize) -> [f32; 4] {
    let c = p.caja;
    if p.letras.len() == n {
        let tinta =
            p.letras[desde..hasta.min(n)]
                .iter()
                .flatten()
                .fold(None::<[f32; 4]>, |u, k| {
                    Some(match u {
                        Some(u) => [
                            u[0].min(k[0]),
                            u[1].min(k[1]),
                            u[2].max(k[2]),
                            u[3].max(k[3]),
                        ],
                        None => *k,
                    })
                });
        if let Some(k) = tinta {
            return [k[0], k[1], k[2] - k[0], k[3] - k[1]];
        }
    }
    if n == 0 {
        return c;
    }
    let por_letra = c[2] / n as f32;
    [
        c[0] + por_letra * desde as f32,
        c[1],
        por_letra * (hasta - desde) as f32,
        c[3],
    ]
}

/// La mediana del tamaño de la letra (el cuerpo del texto).
fn cuerpo(p: &[Pieza]) -> f32 {
    let mut t: Vec<f32> = p.iter().map(|x| x.tam).collect();
    if t.is_empty() {
        return 0.0;
    }
    t.sort_by(|a, b| a.total_cmp(b));
    t[t.len() / 2]
}

/// Si un renglon parece un encabezado: mas grande que el cuerpo, o en
/// negrita y corto, y sin acabar en punto.
fn es_encabezado(p: &Pieza, cuerpo: f32) -> bool {
    let t = p.texto.trim();
    let n = t.chars().count();
    (2..=90).contains(&n)
        && !t.ends_with(['.', ',', ';'])
        && (p.tam >= cuerpo * 1.15 || (p.negrita && n <= 70))
}

/// Los meses, para las fechas dichas en letra.
const MESES: &[&str] = &[
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "setiembre",
    "octubre",
    "noviembre",
    "diciembre",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Si un renglon lleva una fecha («12/03/2026», «3 de marzo de 2026»).
fn tiene_fecha(t: &str) -> bool {
    let n = normalizar(t);
    let c: Vec<char> = n.chars().collect();
    // d/m/a o d-m-a con cifras.
    for i in 0..c.len() {
        if c[i].is_ascii_digit()
            && let Some(&s) = c.get(i + 1).or_else(|| c.get(i + 2))
            && (s == '/' || s == '-' || s == '.')
        {
            let resto: String = c[i..(i + 10).min(c.len())].iter().collect();
            let digitos = resto.chars().filter(|d| d.is_ascii_digit()).count();
            let seps = resto
                .chars()
                .filter(|d| *d == '/' || *d == '-' || *d == '.')
                .count();
            if digitos >= 4 && seps >= 2 {
                return true;
            }
        }
    }
    let pal: Vec<&str> = n
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let cifra = |j: usize| {
        pal.get(j)
            .is_some_and(|x| x.chars().all(|c| c.is_ascii_digit()))
    };
    pal.iter().enumerate().any(|(i, w)| {
        // «3 de marzo», «marzo de 2026», «March 3».
        MESES.contains(w)
            && (cifra(i + 1)
                || i >= 1 && cifra(i - 1)
                || i >= 2 && pal[i - 1] == "de" && cifra(i - 2)
                || pal.get(i + 1) == Some(&"de") && cifra(i + 2))
    })
}

/// Los parrafos de una pagina: renglones seguidos sin un hueco grande entre
/// ellos (mas de media linea de mas) y que no son encabezados.
fn parrafos(p: &[&Pieza], cuerpo: f32) -> Vec<Vec<Pieza>> {
    let mut v: Vec<Vec<Pieza>> = Vec::new();
    let mut ultimo: Option<&Pieza> = None;
    for x in p {
        if es_encabezado(x, cuerpo) {
            ultimo = None;
            continue;
        }
        let nuevo = match ultimo {
            None => true,
            Some(u) => {
                let hueco = x.caja[1] - (u.caja[1] + u.caja[3]);
                hueco > u.caja[3] * 0.6 || x.pagina != u.pagina
            }
        };
        if nuevo {
            v.push(vec![(*x).clone()]);
        } else if let Some(ult) = v.last_mut() {
            ult.push((*x).clone());
        }
        ultimo = Some(x);
    }
    v
}

/// Junta unos renglones en una pieza (su texto y la caja que los cubre).
fn juntar(r: &[Pieza]) -> Option<Pieza> {
    let primero = r.first()?;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in r {
        x0 = x0.min(p.caja[0]);
        y0 = y0.min(p.caja[1]);
        x1 = x1.max(p.caja[0] + p.caja[2]);
        y1 = y1.max(p.caja[1] + p.caja[3]);
    }
    Some(Pieza {
        texto: r
            .iter()
            .map(|p| p.texto.trim())
            .collect::<Vec<_>>()
            .join(" "),
        pagina: primero.pagina,
        caja: [x0, y0, x1 - x0, y1 - y0],
        tam: primero.tam,
        negrita: primero.negrita,
        letras: Vec::new(),
    })
}

/// Cuantos se dan como mucho.
pub const MAXIMO: usize = 12;

/// **Localiza** en `piezas` (los renglones, en orden de lectura) lo que se
/// pide: un `texto` o un `papel`, en la `pagina` dicha o en todas.
pub fn localizar(
    piezas: &[Pieza],
    papel: Papel,
    texto: Option<&str>,
    pagina: Option<u32>,
) -> Vec<Hallado> {
    let en: Vec<&Pieza> = piezas
        .iter()
        .filter(|p| pagina.is_none_or(|n| p.pagina == n) && !p.texto.trim().is_empty())
        .collect();
    let c = cuerpo(&en.iter().map(|p| (*p).clone()).collect::<Vec<_>>());
    let mut v: Vec<(Pieza, String)> = Vec::new();
    let texto = texto.map(str::trim).filter(|t| !t.is_empty());
    match papel {
        Papel::Texto => {
            let Some(q) = texto else {
                return Vec::new();
            };
            let qp: Vec<char> = plegar(q)
                .iter()
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .collect();
            for p in &en {
                let t = plegar(&p.texto);
                if let Some(i) = posicion(&t, &qp) {
                    let mut x = (*p).clone();
                    x.caja = estrechar(p, i, i + qp.len(), t.len());
                    x.texto = p.texto.chars().skip(i).take(qp.len()).collect();
                    x.letras = p.letras.iter().skip(i).take(qp.len()).copied().collect();
                    v.push((x, "el texto, tal cual".into()));
                }
            }
            if v.is_empty() {
                // Aproximado: el renglon con mas palabras de lo buscado.
                let pq = crate::mapa::palabras(q);
                let mut mejor: Option<(usize, &Pieza)> = None;
                for p in &en {
                    let w = crate::mapa::palabras(&p.texto);
                    let k = pq.iter().filter(|x| w.contains(x)).count();
                    if k * 2 >= pq.len().max(1) && mejor.is_none_or(|(m, _)| k > m) {
                        mejor = Some((k, p));
                    }
                }
                if let Some((_, p)) = mejor {
                    v.push((
                        (*p).clone(),
                        "el renglón más parecido (no está tal cual)".into(),
                    ));
                }
            }
        }
        Papel::Titulo => {
            // En la primera pagina dicha (o la 1), arriba: lo de letra mas
            // grande (y en negrita a igualdad), con sus renglones seguidos.
            let n = pagina.unwrap_or_else(|| en.first().map(|p| p.pagina).unwrap_or(1));
            let arriba: Vec<&Pieza> = en
                .iter()
                .copied()
                .filter(|p| p.pagina == n && p.caja[1] < 0.5)
                .collect();
            let max = arriba.iter().map(|p| p.tam).fold(0.0f32, f32::max);
            if max > 0.0 {
                let tope = max * 0.95;
                let grandes: Vec<Pieza> = arriba
                    .iter()
                    .skip_while(|p| p.tam < tope)
                    .take_while(|p| p.tam >= tope)
                    .map(|p| (*p).clone())
                    .collect();
                if let Some(t) = juntar(&grandes) {
                    v.push((t, format!("la letra más grande de arriba de la página {n}")));
                }
            }
        }
        Papel::Encabezados => {
            for p in en.iter().filter(|p| es_encabezado(p, c)) {
                v.push(((*p).clone(), "más grande o en negrita que el texto".into()));
            }
        }
        Papel::Parrafo(k) => {
            if let Some(par) = parrafos(&en, c).get(k - 1).and_then(|r| juntar(r)) {
                v.push((par, format!("el párrafo {k}")));
            }
        }
        Papel::Fecha => {
            for p in en.iter().filter(|p| tiene_fecha(&p.texto)) {
                v.push(((*p).clone(), "lleva una fecha".into()));
            }
        }
        Papel::Firma => {
            // En la ultima pagina, abajo: lo que dice firma o atentamente, o
            // el ultimo renglon corto.
            let n = en.iter().map(|p| p.pagina).max().unwrap_or(1);
            let abajo: Vec<&Pieza> = en
                .iter()
                .copied()
                .filter(|p| p.pagina == n && p.caja[1] > 0.6)
                .collect();
            let dice = abajo.iter().find(|p| {
                let t = normalizar(&p.texto);
                t.contains("firma")
                    || t.contains("atentamente")
                    || t.contains("signature")
                    || t.contains("sincerely")
            });
            if let Some(p) =
                dice.or_else(|| abajo.iter().rev().find(|p| p.texto.chars().count() <= 40))
            {
                v.push(((*p).clone(), format!("abajo de la última página ({n})")));
            }
        }
    }
    v.into_iter()
        .take(MAXIMO)
        .enumerate()
        .map(|(i, (pieza, porque))| Hallado {
            id: format!("L{}", i + 1),
            pieza,
            porque,
        })
        .collect()
}

/// **Lo localizado en texto** para el modelo: cada uno con su pagina y su
/// zona, como la pide `anotar_documento`.
pub fn para_el_modelo(h: &[Hallado], archivo: &str, origen: &str) -> String {
    if h.is_empty() {
        return format!(
            "No encontré eso en «{archivo}» ({origen}). Dilo y pregunta al usuario dónde está; no lo inventes."
        );
    }
    let mut s = format!(
        "En «{archivo}» ({origen}). Para marcarlo, llama a anotar_documento con su archivo, su pagina y su zona:\n"
    );
    for x in h {
        let c = x.pieza.caja;
        let t: String = x.pieza.texto.chars().take(120).collect();
        s.push_str(&format!(
            "- [{}] pág. {}: «{t}» ({}) zona=[{:.3}, {:.3}, {:.3}, {:.3}]\n",
            x.id, x.pieza.pagina, x.porque, c[0], c[1], c[2], c[3]
        ));
    }
    s.trim_end().to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(t: &str, pagina: u32, y: f32, tam: f32, negrita: bool) -> Pieza {
        Pieza {
            texto: t.into(),
            pagina,
            caja: [0.1, y, 0.8, tam / 800.0],
            tam,
            negrita,
            letras: Vec::new(),
        }
    }

    fn documento() -> Vec<Pieza> {
        vec![
            r("Informe de la obra", 1, 0.05, 22.0, true),
            r("Juliaca, 3 de marzo de 2026", 1, 0.09, 11.0, false),
            r("Antecedentes", 1, 0.15, 14.0, true),
            r("El proyecto empezó en enero con la", 1, 0.20, 11.0, false),
            r("cimentación de la losa principal.", 1, 0.215, 11.0, false),
            r("La segunda fase sigue en marzo.", 1, 0.26, 11.0, false),
            r("Atentamente,", 2, 0.80, 11.0, false),
            r("Ing. Ana Quispe", 2, 0.84, 11.0, false),
        ]
    }

    #[test]
    fn el_titulo_los_encabezados_y_el_parrafo() {
        let d = documento();
        let t = localizar(&d, Papel::Titulo, None, None);
        assert_eq!(t[0].pieza.texto, "Informe de la obra");
        assert_eq!(t[0].id, "L1");
        let e = localizar(&d, Papel::Encabezados, None, None);
        assert_eq!(
            e.iter().map(|h| h.pieza.texto.as_str()).collect::<Vec<_>>(),
            vec!["Informe de la obra", "Antecedentes"]
        );
        let p = localizar(&d, Papel::Parrafo(2), None, Some(1));
        assert_eq!(
            p[0].pieza.texto,
            "El proyecto empezó en enero con la cimentación de la losa principal."
        );
        assert!(p[0].pieza.caja[3] > 0.02);
        let f = localizar(&d, Papel::Fecha, None, None);
        assert_eq!(f[0].pieza.texto, "Juliaca, 3 de marzo de 2026");
        assert_eq!(
            localizar(&d, Papel::Firma, None, None)[0].pieza.texto,
            "Atentamente,"
        );
    }

    /// Una hoja de la capa de texto con letras de anchos distintos: la «M»
    /// ancha, la «i» estrecha, un hueco grande entre columnas.
    fn capa() -> (String, Vec<Option<[f32; 4]>>) {
        let mut texto = String::new();
        let mut cajas = Vec::new();
        let mut renglon = |t: &str, y: f32, x0: f32| {
            if !texto.is_empty() {
                texto.push('\n');
                cajas.push(None);
            }
            let mut x = x0;
            for c in t.chars() {
                texto.push(c);
                if c == ' ' {
                    cajas.push(None);
                    x += 0.01;
                    continue;
                }
                let w = match c {
                    'M' | 'W' => 0.03,
                    'i' | 'l' | '.' => 0.005,
                    _ => 0.015,
                };
                // La tinta de lo alto de las mayusculas a lo bajo de los rabos.
                cajas.push(Some([x, y - 0.012, x + w, y + 0.004]));
                x += w;
            }
        };
        renglon("1 Demostración directa ......... 4", 0.20, 0.10);
        renglon("MMMM illi final", 0.25, 0.10);
        (texto, cajas)
    }

    /// **Exacto** (Android `6cc48f2f`): lo localizado cae en la tinta de sus
    /// letras, no a prorrata del renglon.
    #[test]
    fn lo_localizado_cae_en_la_tinta_de_sus_letras() {
        let (texto, cajas) = capa();
        let p = renglones_de_letras(&texto, &cajas, 1);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].texto, "1 Demostración directa ......... 4");
        assert_eq!(p[0].letras.len(), p[0].texto.chars().count());
        // La caja del renglon es la de su tinta.
        assert!((p[0].caja[1] - 0.188).abs() < 1e-4 && (p[0].caja[3] - 0.016).abs() < 1e-4);
        // «illi» tras cuatro M anchas: exacto, de la primera i a la ultima.
        let h = localizar(&p, Papel::Texto, Some("illi"), None);
        let k = h[0].pieza.caja;
        let i0 = p[1].letras[5].unwrap();
        let i3 = p[1].letras[8].unwrap();
        assert!(
            (k[0] - i0[0]).abs() < 1e-5 && (k[0] + k[2] - i3[2]).abs() < 1e-5,
            "{k:?}"
        );
        // A prorrata habria caido sobre las M (el renglon tiene 15 letras).
        let mut sin = p[1].clone();
        sin.letras.clear();
        let aprox = localizar(&[sin], Papel::Texto, Some("illi"), None)[0]
            .pieza
            .caja;
        assert!(
            (aprox[0] - k[0]).abs() > 0.02,
            "la de antes iba corrida: {aprox:?} {k:?}"
        );
        // «Demostración» con tilde y sin ella: la palabra entera, sin el «1».
        let d = localizar(&p, Papel::Texto, Some("demostracion"), None)[0]
            .pieza
            .clone();
        assert_eq!(d.texto, "Demostración");
        assert!(d.caja[0] > p[0].letras[0].unwrap()[2], "no empieza en el 1");
        assert_eq!(d.letras.len(), 12);
        // Caso negativo: lo que no esta no se localiza.
        assert!(localizar(&p, Papel::Texto, Some("indirecta"), None).is_empty());
        // Una hoja sin texto no da renglones.
        assert!(renglones_de_letras("", &[], 1).is_empty());
    }

    #[test]
    fn un_texto_con_su_caja_estrechada() {
        let d = documento();
        let h = localizar(&d, Papel::Texto, Some("LOSA principal"), None);
        assert_eq!(h[0].pieza.texto, "losa principal");
        assert!(h[0].pieza.caja[0] > 0.1 && h[0].pieza.caja[2] < 0.8);
        let s = para_el_modelo(&h, "Informe.pdf", "capa de texto");
        assert!(s.contains("[L1] pág. 1: «losa principal»"), "{s}");
        // Sin tildes y aproximado.
        assert_eq!(localizar(&d, Papel::Texto, Some("empezo"), None).len(), 1);
        assert_eq!(
            localizar(&d, Papel::Texto, Some("fase marzo segunda"), None)[0].porque,
            "el renglón más parecido (no está tal cual)"
        );
        // Caso negativo: lo que no esta no se inventa.
        assert!(localizar(&d, Papel::Texto, Some("ascensor hidráulico"), None).is_empty());
        assert!(para_el_modelo(&[], "X.pdf", "OCR").starts_with("No encontré"));
        assert_eq!(Papel::de("Títulos", None), Some(Papel::Titulo));
        assert_eq!(Papel::de("párrafo", Some(3)), Some(Papel::Parrafo(3)));
        assert_eq!(Papel::de("cosa", None), None);
    }
}
