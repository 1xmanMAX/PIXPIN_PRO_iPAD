//! **El marcador de una tarea** (`MarcadorDeTarea.kt` de Android en su
//! estado final probado, 4919042c): `🔗` + 4 signos `[a-z0-9]` dentro del
//! texto de una casilla, delante de los metadatos del final (`💬` nota, `➕`
//! fecha de creacion, `⏰` hora). Da a una tarea un nombre que no cambia al
//! reordenar la lista: la clave de sus valores propios en
//! `propiedades` del mensaje (`sistema:tareas#<marcador>`).
//!
//! **Nadie lo ve**: quien pinta, busca, copia o exporta el texto pasa por
//! [`visible`]. Puro y linea a linea: poner un marcador cambia solo esa linea.
//!
//! **Este PC anuncia [`CAPACIDAD`]** (`marcas1`): las tareas se leen y se
//! escriben con el marcador aparte (`pindesk_proyecto::mini::Tarea::marca`),
//! y lo demas que ensena el texto de una lista pasa por [`visible`]. Asi un
//! Android puede escribir marcadores en las listas que recibe este PC
//! (`PuertaDelMarcador`). Este PC no pone marcadores nuevos por su cuenta:
//! solo conserva los que hay.
//!
//! Las expresiones de Android se reproducen a mano (sin `regex`): `\s` de
//! Java es solo el blanco ASCII (espacio, `\t`, `\n`, `\x0B`, `\x0C`, `\r`) y
//! `\d`, solo `0-9`.

/// El signo del marcador.
pub const SIGNO: &str = "🔗";
/// La capacidad del saludo: «se leer y escribir tareas con marcador sin
/// ensenarlo». Va en `pindesk_sincro::CAPACIDADES`.
pub const CAPACIDAD: &str = "marcas1";
const ALFABETO: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
const NOTA: &str = "💬";
const RELOJ: &str = "⏰";
const CREADA: &str = "➕";

/// `\s` de Java.
fn blanco(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

/// Si en `b[i..]` empieza `🔗xxxx` como palabra por detras (`(?!\S)`).
fn marca_en(b: &[u8], i: usize) -> bool {
    let s = SIGNO.as_bytes();
    let f = i + s.len() + 4;
    b.len() >= f
        && &b[i..i + s.len()] == s
        && b[i + s.len()..f]
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && (f == b.len() || blanco(b[f]))
}

fn largo_de_marca() -> usize {
    SIGNO.len() + 4
}

/// El marcador de un texto de tarea (el primero, si alguien pego dos).
pub fn de(crudo: &str) -> Option<&str> {
    let b = crudo.as_bytes();
    let mut i = 0;
    while let Some(p) = crudo[i..].find(SIGNO) {
        let q = i + p;
        if (q == 0 || blanco(b[q - 1])) && marca_en(b, q) {
            let d = q + SIGNO.len();
            return Some(&crudo[d..d + 4]);
        }
        i = q + SIGNO.len();
    }
    None
}

/// **Lo que se ve de un texto: sin marcadores** (con el blanco que los
/// separa de lo de delante o, si van primero, de lo de detras). Un enlace
/// `🔗https://…` o `🔗abcde` no se tocan; los saltos de linea, tampoco.
pub fn visible(texto: &str) -> std::borrow::Cow<'_, str> {
    if !texto.contains(SIGNO) {
        return std::borrow::Cow::Borrowed(texto);
    }
    let b = texto.as_bytes();
    let (mut sale, mut i, mut copiado) = (String::with_capacity(texto.len()), 0usize, 0usize);
    let mut cambio = false;
    while i < b.len() {
        if b[i] == b' ' || b[i] == b'\t' {
            let mut j = i;
            while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
                j += 1;
            }
            if marca_en(b, j) {
                sale.push_str(&texto[copiado..i]);
                i = j + largo_de_marca();
                copiado = i;
                cambio = true;
            } else {
                i = j;
            }
        } else if (i == 0 || blanco(b[i - 1])) && marca_en(b, i) {
            sale.push_str(&texto[copiado..i]);
            i += largo_de_marca();
            while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
                i += 1;
            }
            copiado = i;
            cambio = true;
        } else {
            i += 1;
        }
    }
    if !cambio {
        return std::borrow::Cow::Borrowed(texto);
    }
    sale.push_str(&texto[copiado..]);
    std::borrow::Cow::Owned(sale)
}

/// Lo que es `.` y `$` de Java: el texto de una linea acaba en el primer
/// terminador, y detras solo puede quedar ese terminador.
fn terminador(c: char) -> bool {
    matches!(c, '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// El texto de una casilla (`^(\s*)[-*+]\s+\[([ xX])]\s?(.*)$`, la de
/// `mini/Tareas.CASILLA`): su rango en bytes dentro de la linea.
fn casilla(l: &str) -> Option<std::ops::Range<usize>> {
    let b = l.as_bytes();
    let mut p = 0;
    while p < b.len() && blanco(b[p]) {
        p += 1;
    }
    if !matches!(b.get(p), Some(b'-' | b'*' | b'+')) {
        return None;
    }
    p += 1;
    if !b.get(p).is_some_and(|c| blanco(*c)) {
        return None;
    }
    while p < b.len() && blanco(b[p]) {
        p += 1;
    }
    if b.get(p) != Some(&b'[')
        || !matches!(b.get(p + 1), Some(b' ' | b'x' | b'X'))
        || b.get(p + 2) != Some(&b']')
    {
        return None;
    }
    p += 3;
    if p < b.len() && blanco(b[p]) {
        p += 1;
    }
    let fin = l[p..].find(terminador).map_or(l.len(), |q| p + q);
    let resto = &l[fin..];
    if !resto.is_empty() && resto.chars().count() != 1 {
        return None;
    }
    Some(p..fin)
}

/// Los marcadores de un documento de tareas, con cuantas lineas lleva cada uno.
pub fn en_documento(documento: &str) -> std::collections::HashMap<String, usize> {
    let mut r = std::collections::HashMap::new();
    if !documento.contains(SIGNO) {
        return r;
    }
    for l in documento.split('\n') {
        let Some(g) = casilla(l) else { continue };
        if let Some(m) = de(&l[g]) {
            *r.entry(m.to_string()).or_insert(0) += 1;
        }
    }
    r
}

/// Los textos de las casillas (recortados), en su orden.
pub fn casillas(documento: &str) -> Vec<String> {
    documento
        .split('\n')
        .filter_map(|l| casilla(l).map(|g| l[g].trim().to_string()))
        .collect()
}

/// Un marcador que no este ya en `documento`; `azar(n)` da un numero en `0..n`.
pub fn nuevo(documento: &str, mut azar: impl FnMut(usize) -> usize) -> String {
    let usados = en_documento(documento);
    loop {
        let m: String = (0..4)
            .map(|_| ALFABETO[azar(ALFABETO.len()) % ALFABETO.len()] as char)
            .collect();
        if !usados.contains_key(&m) {
            return m;
        }
    }
}

/// Donde empieza `(?:^|\s)➕\s*\d{4}-\d{2}-\d{2}` en `t` (con su blanco).
fn creada(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    let mut i = 0;
    while let Some(p) = t[i..].find(CREADA) {
        let q = i + p;
        let mut k = q + CREADA.len();
        while k < b.len() && blanco(b[k]) {
            k += 1;
        }
        let fecha = b.len() >= k + 10
            && b[k..k + 10].iter().enumerate().all(|(n, c)| {
                if n == 4 || n == 7 {
                    *c == b'-'
                } else {
                    c.is_ascii_digit()
                }
            });
        if fecha {
            if q == 0 {
                return Some(0);
            }
            if blanco(b[q - 1]) {
                return Some(q - 1);
            }
        }
        i = q + CREADA.len();
    }
    None
}

/// El texto de una tarea con su marcador: detras de lo que se lee y delante
/// de los metadatos del final.
pub fn con_marca(texto: &str, marca: &str) -> String {
    let limpio = visible(texto);
    let corte = [limpio.find(NOTA), creada(&limpio), limpio.rfind(RELOJ)]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(limpio.len());
    let antes = limpio[..corte].trim_end();
    let despues = limpio[corte..].trim();
    let marca = format!("{SIGNO}{marca}");
    [antes, marca.as_str(), despues]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `documento` con el marcador `marca` en su casilla numero `indice`. `None`
/// si esa casilla no existe o, dando `crudo`, su texto ya no es ese.
pub fn poner(documento: &str, indice: usize, marca: &str, crudo: Option<&str>) -> Option<String> {
    let mut lineas: Vec<String> = documento.split('\n').map(str::to_string).collect();
    let mut n = 0usize;
    for l in lineas.iter_mut() {
        let Some(g) = casilla(l) else { continue };
        if n != indice {
            n += 1;
            continue;
        }
        if let Some(c) = crudo
            && visible(&l[g.clone()]).trim() != visible(c).trim()
        {
            return None;
        }
        *l = format!(
            "{}{}{}",
            &l[..g.start],
            con_marca(&l[g.clone()], marca),
            &l[g.end..]
        );
        return Some(lineas.join("\n"));
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DOC: &str = "# Compras\n\n\
        - [ ] Cemento ⏫ #obra 🔗k7q2 💬 el gris ➕ 2026-12-01 ⏰ 2026-12-20 10:00\n\
        \x20 - [ ] Pedir precio 🔗sub1\n\
        - [x] Arena 🔗ab12 ➕ 2026-12-02\n\
        - [ ] Grava";

    /// Los casos de `ElMarcadorDeTareaNoSeVeTest` (4919042c) que son de aqui.
    #[test]
    fn visible_como_android() {
        assert_eq!(
            visible(DOC),
            "# Compras\n\n- [ ] Cemento ⏫ #obra 💬 el gris ➕ 2026-12-01 ⏰ 2026-12-20 10:00\n  - [ ] Pedir precio\n- [x] Arena ➕ 2026-12-02\n- [ ] Grava"
        );
        assert_eq!(visible("Arena 🔗ab12"), "Arena");
        assert_eq!(visible("🔗ab12 Arena"), "Arena");
        let igual = "Dos  espacios y 🔗https://ejemplo.invalid/abcd y 🔗ABCD y 🔗abcde";
        assert!(matches!(visible(igual), std::borrow::Cow::Borrowed(_)));
        let nota = "Mira 🔗https://ejemplo.invalid/abcd y 🔗abcd1 junto a 🔗k7q2 al final 🔗zz99";
        assert_eq!(
            visible(nota),
            "Mira 🔗https://ejemplo.invalid/abcd y 🔗abcd1 junto a al final"
        );
    }

    #[test]
    fn leer_contar_y_poner() {
        let m: Vec<Option<&str>> = DOC
            .split('\n')
            .filter_map(casilla_de_prueba)
            .map(de)
            .collect();
        assert_eq!(m, [Some("k7q2"), Some("sub1"), Some("ab12"), None]);
        assert_eq!(de("Ver 🔗https://ejemplo.invalid/abcd"), None);
        assert_eq!(de("Yeso 🔗zz99 fino"), Some("zz99"));
        assert_eq!(en_documento(DOC).len(), 3);
        assert_eq!(casillas(DOC)[3], "Grava");
        assert_eq!(con_marca("Yeso fino", "zz99"), "Yeso fino 🔗zz99");
        assert_eq!(con_marca("🔗zz99 Yeso fino", "zz99"), "Yeso fino 🔗zz99");
        assert_eq!(
            con_marca("Cemento ⏫ #obra 💬 el gris ➕ 2026-12-01", "k7q2"),
            "Cemento ⏫ #obra 🔗k7q2 💬 el gris ➕ 2026-12-01"
        );
        assert_eq!(
            con_marca("Arena ➕ 2026-12-02", "ab12"),
            "Arena 🔗ab12 ➕ 2026-12-02"
        );
        // Solo cambia esa linea; el final de linea de Windows se queda.
        let d = "# T\n- [ ] Uno\r\n- [ ] Dos\r\n";
        assert_eq!(
            poner(d, 1, "x1y2", Some("Dos")).unwrap(),
            "# T\n- [ ] Uno\r\n- [ ] Dos 🔗x1y2\r\n"
        );
        assert_eq!(poner(d, 1, "x1y2", Some("Otra")), None);
        assert_eq!(poner(d, 5, "x1y2", None), None);
        let mut n = 0;
        let m = nuevo(DOC, |_| {
            n += 1;
            n
        });
        assert_eq!(m.len(), 4);
        assert!(!en_documento(DOC).contains_key(&m));
    }

    fn casilla_de_prueba(l: &str) -> Option<&str> {
        casilla(l).map(|g| &l[g])
    }
}
