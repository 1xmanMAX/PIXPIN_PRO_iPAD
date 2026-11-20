//! **Elegir el texto de las hojas en vivo** (Android `b12aebbb`,
//! `SeleccionDeTexto`, 17-nov-2026, el dueño: «arrastro y la selección no me
//! va siguiendo; suelto y se eligió todo»). Lo puro del lector de PDF y de
//! Office del PC, sin ventanas (lo prueba Linux): la capa de texto de cada
//! hoja es su texto letra a letra con la caja de cada letra en fracciones de
//! la hoja (`pindesk_pdf::texto::PaginaDeTexto`, [`crate::capa_de_texto`]).
//!
//! - **Donde cae el raton** ([`letra_debajo`], [`letra_cercana`],
//!   [`punto_en`]): la letra justo debajo (el clic que empieza a elegir) o el
//!   hueco entre letras mas cercano (el cursor que arrastra). Por encima de
//!   la hoja es su principio y por debajo su final, nunca «todo».
//! - **Por letras, palabras, renglones o parrafos** ([`Por`], [`alcance`]):
//!   un clic elige por letras; el doble clic la palabra y, arrastrando, de
//!   palabra en palabra; el triple el renglon; el cuadruple el parrafo.
//! - **Del ancla a la punta** ([`Viva`]): el ancla no se pierde nunca; la
//!   punta va hacia delante o hacia atras, por renglones y por hojas.
//!   Mayus+clic ([`Viva::extender`]) mueve la punta sin perder el ancla, y
//!   las asas ([`asas`]) mueven uno de los dos extremos.
//! - **El texto elegido** ([`texto`]) en el orden de la capa (el de lectura),
//!   con un salto entre hojas.
//! - **El borde que desplaza** ([`auto_desplazamiento`]): arrastrando cerca
//!   del borde de arriba o de abajo (o fuera de la ventana) la hoja corre
//!   sola, mas deprisa cuanto mas al borde.
//!
//! Partes traducidas de pdfcraft (https://github.com/storytold/pdfcraft), MIT OR Apache-2.0, Copyright (c) 2026 ArtCraft Team and the Pdfcraft contributors.
//! (`text.rs`: `word_at` y `line_rects`, la palabra y el renglon de una letra).

use std::ops::Range;

/// La caja de una letra, `[x0, y0, x1, y1]` en fracciones de su hoja.
pub type Caja = [f32; 4];

/// Un sitio del documento: la hoja y el hueco antes de la letra `.1` (de 0
/// a su numero de letras). En orden de lectura.
pub type Punto = (usize, usize);

/// **Lo elegido**: del ancla (donde empezo) a la punta (donde va el raton),
/// en cualquier sentido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seleccion {
    pub ancla: Punto,
    pub punta: Punto,
}

impl Seleccion {
    pub fn en(p: Punto) -> Seleccion {
        Seleccion { ancla: p, punta: p }
    }

    /// El principio y el final, en orden de lectura.
    pub fn ordenada(&self) -> (Punto, Punto) {
        if self.ancla <= self.punta {
            (self.ancla, self.punta)
        } else {
            (self.punta, self.ancla)
        }
    }

    /// Las letras elegidas de la hoja `i`, que tiene `largo` letras.
    pub fn rango_en(&self, i: usize, largo: usize) -> Option<Range<usize>> {
        let (a, b) = self.ordenada();
        if i < a.0 || i > b.0 {
            return None;
        }
        let desde = if i == a.0 { a.1.min(largo) } else { 0 };
        let hasta = if i == b.0 { b.1.min(largo) } else { largo };
        (hasta > desde).then_some(desde..hasta)
    }

    pub fn vacia(&self) -> bool {
        self.ancla == self.punta
    }

    /// Las hojas que toca.
    pub fn hojas(&self) -> std::ops::RangeInclusive<usize> {
        let (a, b) = self.ordenada();
        a.0..=b.0
    }
}

/// **De a cuanto se elige.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Por {
    #[default]
    Letra,
    Palabra,
    Renglon,
    Parrafo,
}

impl Por {
    /// Lo que elige el clic numero `n` seguido (1 el simple, 2 el doble…).
    pub fn de_clics(n: u8) -> Por {
        match n {
            0 | 1 => Por::Letra,
            2 => Por::Palabra,
            3 => Por::Renglon,
            _ => Por::Parrafo,
        }
    }
}

fn dentro(c: &Caja, x: f32, y: f32) -> bool {
    x >= c[0] && x <= c[2] && y >= c[1] && y <= c[3]
}

/// **La letra que hay justo debajo** de un punto de la hoja (en fracciones),
/// si hay una: el clic que empieza a elegir tiene que caer en el texto.
pub fn letra_debajo(cajas: &[Option<Caja>], x: f32, y: f32) -> Option<usize> {
    cajas
        .iter()
        .position(|c| c.as_ref().is_some_and(|c| dentro(c, x, y)))
}

/// **El hueco entre letras mas cercano** a un punto (el cursor de elegir): el
/// renglon mas cercano a su altura y, en el, la letra mas cercana; a la
/// derecha de su mitad, el hueco de despues. `None` sin texto.
pub fn letra_cercana(cajas: &[Option<Caja>], x: f32, y: f32) -> Option<usize> {
    let distancia = |a: f32, b0: f32, b1: f32| {
        if a < b0 {
            b0 - a
        } else if a > b1 {
            a - b1
        } else {
            0.0
        }
    };
    let mut mejor: Option<(f32, f32, usize, Caja)> = None;
    for (i, c) in cajas.iter().enumerate() {
        let Some(c) = c else { continue };
        let dy = distancia(y, c[1], c[3]);
        let dx = distancia(x, c[0], c[2]);
        let mejora = match mejor {
            None => true,
            Some((my, mx, _, _)) => dy + 1e-4 < my || ((dy - my).abs() <= 1e-4 && dx < mx),
        };
        if mejora {
            mejor = Some((dy, dx, i, *c));
        }
    }
    let (_, _, i, c) = mejor?;
    Some(if x > (c[0] + c[2]) / 2.0 { i + 1 } else { i })
}

/// **El hueco bajo el raton arrastrando**, aunque se salga de la hoja: por
/// encima de ella su principio, por debajo su final (Android `b12aebbb`: antes
/// un punto fuera de la hoja elegia «todo»); a los lados, el renglon de esa
/// altura. `None` sin texto.
pub fn punto_en(cajas: &[Option<Caja>], x: f32, y: f32) -> Option<usize> {
    let primera = cajas
        .iter()
        .flatten()
        .map(|c| c[1])
        .fold(f32::MAX, f32::min);
    let ultima = cajas
        .iter()
        .flatten()
        .map(|c| c[3])
        .fold(f32::MIN, f32::max);
    if primera > ultima {
        return None;
    }
    // Por encima del texto de la hoja (o de ella), su principio; por debajo,
    // su final.
    if y < primera {
        return Some(0);
    }
    if y > ultima {
        return Some(cajas.len());
    }
    letra_cercana(cajas, x.clamp(0.0, 1.0), y)
}

fn de_palabra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// **La palabra de la letra `k`**: las letras y cifras seguidas a su
/// alrededor; un signo es el solo.
pub fn palabra_en(letras: &[char], k: usize) -> Range<usize> {
    if k >= letras.len() {
        return letras.len()..letras.len();
    }
    if !de_palabra(letras[k]) {
        return k..k + 1;
    }
    let mut a = k;
    while a > 0 && de_palabra(letras[a - 1]) {
        a -= 1;
    }
    let mut b = k + 1;
    while b < letras.len() && de_palabra(letras[b]) {
        b += 1;
    }
    a..b
}

/// **El renglon de la letra `k`**: las letras a su alrededor que caen a su
/// altura, sin pasar de un salto de renglon. Los blancos sin caja (los que
/// se anaden entre palabras) cuentan si los rodean letras del renglon.
pub fn renglon_en(letras: &[char], cajas: &[Option<Caja>], k: usize) -> Range<usize> {
    let n = letras.len().min(cajas.len());
    let Some(Some(c)) = cajas.get(k) else {
        return k.min(n)..(k + 1).min(n);
    };
    let centro = (c[1] + c[3]) / 2.0;
    let en_el_renglon = |i: usize| -> Option<bool> {
        if letras.get(i) == Some(&'\n') {
            return Some(false);
        }
        cajas
            .get(i)?
            .as_ref()
            .map(|o| centro >= o[1] && centro <= o[3])
    };
    let mut a = k;
    let mut i = k;
    while i > 0 {
        i -= 1;
        match en_el_renglon(i) {
            Some(true) => a = i,
            Some(false) => break,
            None => {}
        }
    }
    let mut b = k + 1;
    let mut i = k + 1;
    while i < n {
        match en_el_renglon(i) {
            Some(true) => b = i + 1,
            Some(false) => break,
            None => {}
        }
        i += 1;
    }
    a..b
}

/// **El parrafo de la letra `k`**: sus renglones seguidos, hasta un renglon
/// vacio o un hueco de mas de medio renglon entre uno y otro (o una sangria
/// que empieza otro: el renglon de antes acaba mucho antes del margen).
pub fn parrafo_en(letras: &[char], cajas: &[Option<Caja>], k: usize) -> Range<usize> {
    let n = letras.len().min(cajas.len());
    if k >= n {
        return n..n;
    }
    let caja_de = |r: &Range<usize>| -> Option<Caja> {
        cajas[r.clone()]
            .iter()
            .flatten()
            .fold(None, |u: Option<Caja>, c| {
                Some(match u {
                    Some(u) => [
                        u[0].min(c[0]),
                        u[1].min(c[1]),
                        u[2].max(c[2]),
                        u[3].max(c[3]),
                    ],
                    None => *c,
                })
            })
    };
    let primera_con_caja = |desde: usize, hacia_atras: bool| -> Option<usize> {
        if hacia_atras {
            (0..desde).rev().find(|&i| cajas[i].is_some())
        } else {
            (desde..n).find(|&i| cajas[i].is_some())
        }
    };
    let Some(k) = primera_con_caja(k, false).or_else(|| primera_con_caja(k, true)) else {
        return k..k + 1;
    };
    let mut r = renglon_en(letras, cajas, k);
    let Some(mut caja) = caja_de(&r) else {
        return r;
    };
    // Lo que separa dos renglones del mismo parrafo.
    let sigue = |arriba: Caja, abajo: Caja, entre: &[char]| -> bool {
        let alto = (arriba[3] - arriba[1]).max(abajo[3] - abajo[1]);
        let hueco = abajo[1] - arriba[3];
        let vacio = entre.iter().filter(|c| **c == '\n').count() >= 2;
        !vacio && hueco <= alto * 0.6 && hueco > -alto
    };
    let (mut a, mut b) = (r.start, r.end);
    // Hacia atras.
    let mut arriba = caja;
    while let Some(j) = primera_con_caja(a, true) {
        let otro = renglon_en(letras, cajas, j);
        let Some(c) = caja_de(&otro) else { break };
        if !sigue(c, arriba, &letras[otro.end..a]) {
            break;
        }
        a = otro.start;
        arriba = c;
    }
    // Hacia delante.
    while let Some(j) = primera_con_caja(b, false) {
        let otro = renglon_en(letras, cajas, j);
        let Some(c) = caja_de(&otro) else { break };
        if !sigue(caja, c, &letras[b..otro.start]) {
            break;
        }
        b = otro.end;
        caja = c;
    }
    r.start = a;
    r.end = b;
    r
}

/// **Lo que elige `por` alrededor de la letra `k`** (para [`Por::Letra`],
/// el hueco `k..k`).
pub fn alcance(letras: &[char], cajas: &[Option<Caja>], k: usize, por: Por) -> Range<usize> {
    match por {
        Por::Letra => k..k,
        Por::Palabra => palabra_en(letras, k),
        Por::Renglon => renglon_en(letras, cajas, k),
        Por::Parrafo => parrafo_en(letras, cajas, k),
    }
}

/// **Lo elegido mientras se elige**: la seleccion, de a cuanto y lo que se
/// eligio con el primer clic (la palabra del doble clic), que se queda
/// siempre dentro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viva {
    pub sel: Seleccion,
    pub por: Por,
    /// La hoja y las letras del primer clic ([`alcance`]).
    pub inicio: (usize, Range<usize>),
}

impl Viva {
    /// **El clic que empieza**: en la hoja `hoja`, sobre la letra `k` (o en
    /// el hueco `k`, por letras), elegido `por`.
    pub fn empezar(
        hoja: usize,
        letras: &[char],
        cajas: &[Option<Caja>],
        k: usize,
        por: Por,
    ) -> Viva {
        let r = alcance(letras, cajas, k, por);
        Viva {
            sel: Seleccion {
                ancla: (hoja, r.start),
                punta: (hoja, r.end),
            },
            por,
            inicio: (hoja, r),
        }
    }

    /// **El raton se movio** a la letra (o el hueco, por letras) `k` de la
    /// hoja `hoja`: la punta va alli, de unidad en unidad, hacia delante o
    /// hacia atras, sin soltar lo del primer clic.
    pub fn llevar(&mut self, hoja: usize, letras: &[char], cajas: &[Option<Caja>], k: usize) {
        let (h0, r0) = (self.inicio.0, self.inicio.1.clone());
        if self.por == Por::Letra {
            self.sel.punta = (hoja, k);
            return;
        }
        // Por palabras, la de debajo (el hueco del final cae en la de antes).
        let k = if k >= letras.len() && k > 0 { k - 1 } else { k };
        let r = alcance(letras, cajas, k, self.por);
        if (hoja, r.start) < (h0, r0.start) {
            self.sel.ancla = (h0, r0.end);
            self.sel.punta = (hoja, r.start);
        } else {
            self.sel.ancla = (h0, r0.start);
            self.sel.punta = (hoja, r.end.max(if hoja == h0 { r0.end } else { 0 }));
        }
    }

    /// **Mayus+clic**: la punta va al hueco `punto` y el ancla se queda.
    pub fn extender(sel: Seleccion, punto: Punto) -> Seleccion {
        Seleccion {
            ancla: sel.ancla,
            punta: punto,
        }
    }
}

/// **El texto elegido**, de la ancla a la punta en el orden de la capa de
/// texto (el de lectura), con un salto entre hojas. `letras(i)` da las de la
/// hoja `i` (las que no han llegado no ponen nada).
pub fn texto<'a>(sel: Seleccion, letras: impl Fn(usize) -> Option<&'a [char]>) -> String {
    let mut salida = String::new();
    for i in sel.hojas() {
        let Some(l) = letras(i) else { continue };
        if let Some(r) = sel.rango_en(i, l.len()) {
            if !salida.is_empty() && !salida.ends_with('\n') {
                salida.push('\n');
            }
            salida.extend(&l[r]);
        }
    }
    salida
}

/// **Las asas de lo elegido en la hoja `i`**: la caja de su primera letra
/// elegida (el asa del principio va a su izquierda) y la de la ultima (el
/// del final, a su derecha), si caen en esa hoja. En fracciones.
pub fn asas(sel: Seleccion, i: usize, cajas: &[Option<Caja>]) -> (Option<Caja>, Option<Caja>) {
    let Some(r) = sel.rango_en(i, cajas.len()) else {
        return (None, None);
    };
    let (a, b) = sel.ordenada();
    let primera = (a.0 == i)
        .then(|| cajas[r.clone()].iter().flatten().next().copied())
        .flatten();
    let ultima = (b.0 == i)
        .then(|| cajas[r].iter().flatten().next_back().copied())
        .flatten();
    (primera, ultima)
}

/// Cual de los dos extremos se coge con un asa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asa {
    Principio,
    Final,
}

/// **Coger un asa**: lo elegido con el otro extremo de ancla y el cogido de
/// punta, para seguir arrastrandolo por letras.
pub fn coger(sel: Seleccion, asa: Asa) -> Seleccion {
    let (a, b) = sel.ordenada();
    match asa {
        Asa::Principio => Seleccion { ancla: b, punta: a },
        Asa::Final => Seleccion { ancla: a, punta: b },
    }
}

/// **Cuanto correr la hoja en este paso** con el raton a `y` en una ventana
/// de `alto` px: hacia arriba (negativo) en la franja de `zona` px de arriba,
/// hacia abajo en la de abajo, mas deprisa cuanto mas al borde y del todo
/// fuera de la ventana, hasta `maximo` px; cero en medio.
pub fn auto_desplazamiento(y: f32, alto: f32, zona: f32, maximo: f32) -> f32 {
    if alto <= 0.0 || zona <= 0.0 || !y.is_finite() {
        return 0.0;
    }
    let z = zona.min(alto / 3.0);
    if y < z {
        -maximo * ((z - y) / z).clamp(0.0, 1.0)
    } else if y > alto - z {
        maximo * ((y - (alto - z)) / z).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un renglon por cada texto, a la altura que se diga, letra a letra
    /// (cada una 0,01 de ancho, sin caja los blancos).
    fn hoja(renglones: &[(&str, f32)]) -> (Vec<char>, Vec<Option<Caja>>) {
        let mut l = Vec::new();
        let mut c = Vec::new();
        for (n, (r, y)) in renglones.iter().enumerate() {
            if n > 0 {
                l.push('\n');
                c.push(None);
            }
            for (k, ch) in r.chars().enumerate() {
                l.push(ch);
                c.push(if ch == ' ' {
                    None
                } else {
                    Some([0.1 + k as f32 * 0.01, *y, 0.11 + k as f32 * 0.01, y + 0.02])
                });
            }
        }
        (l, c)
    }

    fn cadena(l: &[char], r: Range<usize>) -> String {
        l[r].iter().collect()
    }

    fn doc() -> (Vec<char>, Vec<Option<Caja>>) {
        hoja(&[
            ("Hola mundo, adios", 0.10),
            ("sigue el parrafo", 0.125),
            ("Otro parrafo", 0.30),
        ])
    }

    #[test]
    fn el_raton_da_con_la_letra_de_debajo_y_con_el_hueco_mas_cercano() {
        let (_, c) = doc();
        // Sobre la «m» de mundo (la letra 5): justo debajo.
        assert_eq!(letra_debajo(&c, 0.155, 0.11), Some(5));
        // En el blanco entre palabras o fuera del texto, ninguna.
        assert_eq!(letra_debajo(&c, 0.145, 0.11), None);
        assert_eq!(letra_debajo(&c, 0.8, 0.8), None);
        // El hueco: a la izquierda de la mitad de la «m», antes; a la derecha, despues.
        assert_eq!(letra_cercana(&c, 0.152, 0.11), Some(5));
        assert_eq!(letra_cercana(&c, 0.158, 0.11), Some(6));
        // Pasado el final del renglon, su final (17 letras).
        assert_eq!(letra_cercana(&c, 0.9, 0.11), Some(17));
        // Por encima de la hoja, el principio; por debajo, el final: nunca «todo».
        assert_eq!(punto_en(&c, 0.5, -0.3), Some(0));
        assert_eq!(punto_en(&c, 0.5, 1.4), Some(c.len()));
        // Arriba del texto pero dentro de la hoja, a la izquierda: el principio.
        assert_eq!(punto_en(&c, 0.05, 0.02), Some(0));
        // Caso negativo: una hoja sin texto no da nada.
        assert_eq!(letra_cercana(&[None, None], 0.5, 0.5), None);
        assert_eq!(punto_en(&[], 0.5, 0.5), None);
    }

    #[test]
    fn la_palabra_el_renglon_y_el_parrafo_de_una_letra() {
        let (l, c) = doc();
        assert_eq!(cadena(&l, palabra_en(&l, 6)), "mundo");
        assert_eq!(cadena(&l, palabra_en(&l, 10)), ",", "la coma sola");
        assert_eq!(cadena(&l, palabra_en(&l, 0)), "Hola");
        assert_eq!(palabra_en(&l, 999), l.len()..l.len());
        assert_eq!(cadena(&l, renglon_en(&l, &c, 6)), "Hola mundo, adios");
        assert_eq!(cadena(&l, renglon_en(&l, &c, 20)), "sigue el parrafo");
        // El parrafo: los dos primeros renglones, juntos; el tercero va aparte
        // (hay un hueco de casi diez renglones).
        assert_eq!(
            cadena(&l, parrafo_en(&l, &c, 20)),
            "Hola mundo, adios\nsigue el parrafo"
        );
        assert_eq!(
            cadena(&l, parrafo_en(&l, &c, 2)),
            cadena(&l, parrafo_en(&l, &c, 20))
        );
        let ultimo = l.len() - 3;
        assert_eq!(cadena(&l, parrafo_en(&l, &c, ultimo)), "Otro parrafo");
        assert_eq!(Por::de_clics(1), Por::Letra);
        assert_eq!(Por::de_clics(2), Por::Palabra);
        assert_eq!(Por::de_clics(3), Por::Renglon);
        assert_eq!(Por::de_clics(4), Por::Parrafo);
    }

    #[test]
    fn arrastrar_elige_en_vivo_hacia_delante_y_hacia_atras_por_hojas() {
        let (l, c) = doc();
        let (l2, c2) = hoja(&[("segunda hoja", 0.1)]);
        let letras = |i: usize| -> Option<&[char]> {
            match i {
                0 => Some(&l),
                1 => Some(&l2),
                _ => None,
            }
        };
        // Por letras desde la «m» de mundo.
        let mut v = Viva::empezar(0, &l, &c, 5, Por::Letra);
        assert!(v.sel.vacia());
        v.llevar(0, &l, &c, 13);
        assert_eq!(texto(v.sel, letras), "mundo, a");
        // Hacia atras, antes del ancla: tambien sigue.
        v.llevar(0, &l, &c, 0);
        assert_eq!(texto(v.sel, letras), "Hola ");
        // A la hoja siguiente: hasta el final de esta y lo de aquella, en orden.
        v.llevar(1, &l2, &c2, 7);
        assert_eq!(
            texto(v.sel, letras),
            "mundo, adios\nsigue el parrafo\nOtro parrafo\nsegunda"
        );
        // Por palabras (doble clic en «mundo») arrastrando a la «d» de adios:
        // de palabra entera en palabra entera.
        let mut v = Viva::empezar(0, &l, &c, 6, Por::Palabra);
        assert_eq!(texto(v.sel, letras), "mundo");
        v.llevar(0, &l, &c, 13);
        assert_eq!(texto(v.sel, letras), "mundo, adios");
        // Hacia atras: «Hola mundo» (mundo nunca se suelta).
        v.llevar(0, &l, &c, 1);
        assert_eq!(texto(v.sel, letras), "Hola mundo");
        // Por renglones al renglon de abajo.
        let mut v = Viva::empezar(0, &l, &c, 2, Por::Renglon);
        v.llevar(0, &l, &c, 20);
        assert_eq!(texto(v.sel, letras), "Hola mundo, adios\nsigue el parrafo");
        // Caso negativo: una hoja que no ha llegado no pone nada.
        let s = Seleccion {
            ancla: (2, 0),
            punta: (3, 5),
        };
        assert_eq!(texto(s, letras), "");
    }

    #[test]
    fn mayus_clic_extiende_y_las_asas_mueven_cada_extremo() {
        let (l, c) = doc();
        let letras = |_: usize| -> Option<&[char]> { Some(&l) };
        let v = Viva::empezar(0, &l, &c, 6, Por::Palabra);
        // Mayus+clic al final de «adios»: el ancla («mundo») se queda.
        let s = Viva::extender(v.sel, (0, 17));
        assert_eq!(texto(s, letras), "mundo, adios");
        // Y otra vez antes del ancla: de alli al principio de mundo.
        let s = Viva::extender(s, (0, 0));
        assert_eq!(texto(s, letras), "Hola ");
        // Las asas: la caja de la primera y la ultima letra elegidas.
        let s = Seleccion {
            ancla: (0, 5),
            punta: (0, 10),
        };
        let (a, b) = asas(s, 0, &c);
        assert_eq!(a, c[5]);
        assert_eq!(b, c[9]);
        // Coger el asa del principio: el final es el ancla y se arrastra el
        // principio, aunque se elija al reves.
        let al_reves = Seleccion {
            ancla: (0, 10),
            punta: (0, 5),
        };
        let mut g = coger(al_reves, Asa::Principio);
        assert_eq!(g.ancla, (0, 10));
        g.punta = (0, 0);
        assert_eq!(texto(g, letras), "Hola mundo");
        let mut g = coger(al_reves, Asa::Final);
        g.punta = (0, 17);
        assert_eq!(texto(g, letras), "mundo, adios");
        // Caso negativo: en otra hoja no hay asas.
        assert_eq!(asas(s, 3, &c), (None, None));
    }

    #[test]
    fn el_borde_desplaza_mas_deprisa_cuanto_mas_cerca() {
        assert_eq!(auto_desplazamiento(500.0, 1000.0, 60.0, 30.0), 0.0);
        assert!(auto_desplazamiento(30.0, 1000.0, 60.0, 30.0) < 0.0);
        assert_eq!(auto_desplazamiento(-50.0, 1000.0, 60.0, 30.0), -30.0);
        assert_eq!(auto_desplazamiento(1200.0, 1000.0, 60.0, 30.0), 30.0);
        let cerca = auto_desplazamiento(990.0, 1000.0, 60.0, 30.0);
        let lejos = auto_desplazamiento(950.0, 1000.0, 60.0, 30.0);
        assert!(cerca > lejos && lejos > 0.0);
        // Una ventana diminuta: la franja no pasa de un tercio.
        assert!(auto_desplazamiento(50.0, 90.0, 60.0, 30.0) == 0.0);
        assert_eq!(auto_desplazamiento(f32::NAN, 1000.0, 60.0, 30.0), 0.0);
    }
}
